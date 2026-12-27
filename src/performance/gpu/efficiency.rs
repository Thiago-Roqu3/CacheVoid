//! Session-only power caps. Never combine a cap with voltage, clock or fan writes.
use super::*;
const LEVELS: usize = STEPS;
pub(super) const CHOSEN: usize = ACTIVE + 1;

pub(super) fn target(stock: u32, stage: usize) -> u32 {
    if stage == 0 {
        return stock;
    }
    // Round up to whole watts so the maximum reduction never exceeds 20%.
    (stock * (100 - 5 * stage as u32)).div_ceil(100_000) * 1000
}
fn plan(low: u32, stock: u32, high: u32) -> Result<Vec<u32>> {
    if low == 0 || stock > high || stock > 2_000_000 || stock <= low {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut levels = vec![stock];
    for i in 1..=LEVELS {
        let cap = target(stock, i);
        if cap < low || cap >= levels[i - 1] {
            break;
        }
        levels.push(cap);
    }
    if levels.len() < 2 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(levels)
}
fn profile(card: &Card<'_>) -> Result<()> {
    card.check_profile()?;
    if card.clock()?.value != 0 || card.offset(true)?.value != 0 {
        return Err(changed());
    }
    thermal(card.temperature()?)
}
fn limits(card: &Card<'_>) -> Result<Vec<u32>> {
    profile(card)?;
    let (low, stock, high) = card.bounds()?;
    if card.requested()? != stock || card.enforced()? != stock {
        return Err(Error::other(tr!(
            "Restaure o limite de potência original.",
            "Restore the default power limit.",
            "Restaura el límite de potencia original."
        )));
    }
    card.draw(&mut 0)?;
    plan(low, stock, high)
}
pub(super) fn available(card: &Card<'_>) -> Result<i32> {
    Ok(limits(card)?[0] as i32)
}

trait Power {
    fn requested(&self) -> Result<u32>;
    fn enforced(&self) -> Result<u32>;
    fn write(&self, mw: u32) -> Result<()>;
}
impl Power for Card<'_> {
    fn requested(&self) -> Result<u32> {
        Card::requested(self)
    }
    fn enforced(&self) -> Result<u32> {
        Card::enforced(self)
    }
    fn write(&self, mw: u32) -> Result<()> {
        self.set_power(mw)
    }
}
struct Guard<'a> {
    gpu: &'a dyn Power,
    levels: Vec<u32>,
    current: u32,
    pending: Option<u32>,
}
impl Guard<'_> {
    fn verify(&self) -> Result<()> {
        if self.gpu.requested()? != self.current || self.gpu.enforced()? != self.current {
            return Err(Error::other("NVML • limite de potência divergente"));
        }
        Ok(())
    }
    fn apply(&mut self, index: usize) -> Result<()> {
        let next = *self.levels.get(index).ok_or(io::ErrorKind::InvalidInput)?;
        self.verify()?;
        if next == self.current {
            return Ok(());
        }
        self.pending = Some(next);
        self.gpu.write(next)?;
        std::thread::sleep(Duration::from_millis(200));
        if self.gpu.requested()? != next {
            return Err(changed());
        }
        self.current = next;
        self.pending = None;
        self.verify()
    }
    fn restore(&mut self) -> Result<()> {
        let stock = self.levels[0];
        if self.current == stock && self.pending.is_none() {
            return Ok(());
        }
        let actual = self.gpu.requested()?;
        if actual != stock {
            if actual != self.current && Some(actual) != self.pending {
                return Err(changed());
            }
            self.gpu.write(stock)?;
            std::thread::sleep(Duration::from_millis(200));
        }
        if self.gpu.requested()? != stock || self.gpu.enforced()? != stock {
            return Err(changed());
        }
        self.current = stock;
        self.pending = None;
        Ok(())
    }
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    rate: f64,
    watts: f64,
}
impl Sample {
    fn score(self) -> f64 {
        self.rate / self.watts
    }
    fn qualifies(self, reference: Self) -> bool {
        self.rate >= reference.rate * 0.95
            && self.watts <= reference.watts * 0.98
            && self.score() >= reference.score() * 1.02
    }
}
fn measure(
    w: &Worker,
    card: &Card<'_>,
    guard: &Guard<'_>,
    load: &mut Load,
) -> Result<Option<Sample>> {
    let mut last = 0;
    let mut rates = [0.; 5];
    let mut watts = [0.; 5];
    #[cfg(test)]
    let mut peak = 0;
    // Discard two seconds for clocks and power readings to settle.
    for second in 0..7 {
        let start = Instant::now();
        let mut count = 0;
        for _ in 0..4 {
            if w.stopped(0) {
                return Ok(None);
            }
            guard.verify()?;
            let t = card.temperature()?;
            thermal(t)?;
            if t >= 72 {
                return Err(Error::other(format!("GPU • {t} °C ≥ 72 °C")));
            }
            #[cfg(test)]
            {
                peak = peak.max(t);
            }
            let tick = Instant::now();
            while tick.elapsed() < Duration::from_millis(250) {
                load.power_batch()?;
                count += 1;
            }
        }
        let rate = f64::from(count) / start.elapsed().as_secs_f64();
        let draw = card.draw(&mut last)?;
        profile(card)?;
        if second >= 2 {
            if !card.loaded()? {
                return Err(Error::other("GPU • carga insuficiente para comparar"));
            }
            rates[second - 2] = rate;
            watts[second - 2] = draw;
        }
    }
    rates.sort_by(f64::total_cmp);
    watts.sort_by(f64::total_cmp);
    let sample = Sample {
        rate: rates[2],
        watts: watts[2],
    };
    #[cfg(test)]
    println!("limit={}mW peak={peak}C {sample:?}", guard.current);

    Ok(Some(sample))
}
fn scan(w: &Worker, card: &Card<'_>, g: &mut Guard<'_>) -> Result<()> {
    if w.stopped(0) {
        return Ok(());
    }
    let mut load = Load::new(&card.board)?;
    w.signals.send(BASE)?;
    let Some(reference) = measure(w, card, g, &mut load)? else {
        return Ok(());
    };
    let mut best = None;
    let mut score = reference.score();
    for i in 1..g.levels.len() {
        if w.stopped(0) {
            return Ok(());
        }
        profile(card)?;
        g.apply(i)?;
        w.signals.send(BASE + i)?;
        let Some(sample) = measure(w, card, g, &mut load)? else {
            return Ok(());
        };
        if sample.qualifies(reference) && sample.score() > score {
            best = Some(i);
            score = sample.score();
        }
    }
    let Some(i) = best else { return Ok(()) };
    if w.stopped(0) {
        return Ok(());
    }
    g.apply(i)?;
    w.signals.send(CHOSEN + i)?;
    let Some(recheck) = measure(w, card, g, &mut load)? else {
        return Ok(());
    };
    if !recheck.qualifies(reference) {
        return Ok(());
    }
    drop(load);
    g.verify()?;
    w.active()?;
    while !w.stopped(500) {
        g.verify()?;
        profile(card)?;
    }
    Ok(())
}

pub(super) fn run(w: &Worker, card: &Card<'_>) -> Result<()> {
    let levels = limits(card)?;
    admin::confirm(&format!(
        "{} • Eficiência automática\nTeste Direct3D entre {:.1} e {:.1} W. Pode reduzir desempenho e causar instabilidade. Salve o trabalho. O ajuste vale até parar ou sair.",
        card.board.label(),
        *levels.last().unwrap() as f64 / 1000.,
        levels[0] as f64 / 1000.
    ))?;
    execute(w, card, levels)
}
fn execute(w: &Worker, card: &Card<'_>, levels: Vec<u32>) -> Result<()> {
    if card.temperature()? >= 72 {
        return Err(Error::other("GPU ≥ 72 °C"));
    }
    if limits(card)? != levels {
        return Err(changed());
    }
    let mut g = Guard {
        gpu: card,
        current: levels[0],
        levels,
        pending: None,
    };
    let result = scan(w, card, &mut g);
    for _ in 0..3 {
        if g.restore().is_ok() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(Error::other(
        "Não foi possível confirmar a restauração do limite de potência. Confira o driver NVIDIA.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Mock(Cell<u32>);
    impl Power for Mock {
        fn requested(&self) -> Result<u32> {
            Ok(self.0.get())
        }
        fn enforced(&self) -> Result<u32> {
            self.requested()
        }
        fn write(&self, mw: u32) -> Result<()> {
            self.0.set(mw);
            Ok(())
        }
    }
    #[test]
    fn range_and_performance() {
        assert_eq!(
            plan(90000, 115000, 115000).unwrap(),
            [115000, 110000, 104000, 98000, 92000]
        );
        assert_eq!(plan(105000, 115000, 115000).unwrap(), [115000, 110000]);
        assert!(plan(115000, 115000, 115000).is_err());
        let a = Sample {
            rate: 100.,
            watts: 100.,
        };
        assert!(
            Sample {
                rate: 96.,
                watts: 90.
            }
            .qualifies(a)
        );
        assert!(
            !Sample {
                rate: 94.,
                watts: 80.
            }
            .qualifies(a)
        );
        assert!(
            !Sample {
                rate: 100.,
                watts: 99.
            }
            .qualifies(a)
        );
        assert!(
            !Sample {
                rate: 95.,
                watts: 96.
            }
            .qualifies(a)
        );
    }
    #[test]
    fn partial_write_restores_prior_limit() {
        let gpu = Mock(Cell::new(110000));
        let mut g = Guard {
            gpu: &gpu,
            current: 115000,
            levels: vec![115000, 110000],
            pending: Some(110000),
        };
        g.restore().unwrap();
        assert_eq!(gpu.0.get(), 115000);
    }
    #[test]
    fn rollback_and_foreign_limit() {
        let gpu = Mock(Cell::new(115000));
        let mut g = Guard {
            gpu: &gpu,
            current: 115000,
            levels: vec![115000, 110000],
            pending: None,
        };
        assert!(g.apply(2).is_err());
        g.apply(1).unwrap();
        g.restore().unwrap();
        assert_eq!(gpu.0.get(), 115000);
        g.apply(1).unwrap();
        gpu.0.set(96000);
        assert!(g.restore().is_err());
        drop(g);
        assert_eq!(gpu.0.get(), 96000);
    }
}
