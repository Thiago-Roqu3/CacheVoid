//! Session-only power scans. Only the combined profile owns clocks and cooling.
#[path = "combined.rs"]
pub(in crate::performance::gpu) mod combined;
use super::*;
use combined::Boost;
const LEVELS: usize = STEPS;
pub(super) const CHOSEN: usize = ACTIVE + 1;
// Diagnostic events only. None can select a stage or signal activation.
pub(super) const LOW_RATE: usize = CHOSEN + STEPS + 1;
pub(super) const HIGH_DRAW: usize = LOW_RATE + 1;
pub(super) const LOW_EFFICIENCY: usize = HIGH_DRAW + 1;

fn target(stock: u32, stage: usize) -> u32 {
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
// Limits are native to the adapter: milliwatts for NVML and IGCL,
// percent of factory power for ADLX. Never convert AMD percentages to watts.
pub(in crate::performance::gpu) trait Power {
    fn requested(&self) -> Result<u32>;
    fn enforced(&self) -> Result<u32>;
    fn write(&self, limit: u32) -> Result<()>;
}
#[derive(Default)]
pub(in crate::performance::gpu) struct Window {
    pub last: u64,
    pub counters: Option<[f64; 3]>,
}
pub(in crate::performance::gpu) trait Adapter: Power {
    fn board(&self) -> &Board;
    fn levels(&self) -> Result<Vec<u32>>;
    fn temperature(&self) -> Result<u32>;
    fn profile(&self) -> Result<()>;
    fn memory_bytes(&self) -> bool {
        false
    }
    // During a combined scan the two offsets are verified by their own guards.
    fn combined_profile(&self) -> Result<()> {
        self.profile()
    }
    fn begin(&self) -> Result<Window> {
        Ok(Window::default())
    }
    fn sample(&self, window: &mut Window) -> Result<(f64, bool)>;
    fn authorize(&self) -> Result<()> {
        Ok(())
    }
}
// Small GPUs may have less than one watt between nominal 5% stages.
// Round the reduction down to a supported increment and skip duplicates.
pub(in crate::performance::gpu) fn steps(
    low: u32,
    stock: u32,
    high: u32,
    step: u32,
) -> Result<Vec<u32>> {
    if step == 0 || low == 0 || stock > 2_000_000 || stock > high || stock <= low {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut levels = vec![stock];
    for i in 1..=LEVELS {
        let reduction = (stock * i as u32 / 20 / step) * step;
        let next = stock - reduction;
        if next < low {
            break;
        }
        if Some(&next) != levels.last() {
            levels.push(next)
        }
    }
    if levels.len() < 2 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(levels)
}
pub(super) fn check_controller() -> Result<()> {
    if crate::cache::processes()?.contains("msiafterburner") {
        return Err(Error::other(tr!(
            "O MSI Afterburner está aberto. Restaure o padrão, feche o MSI e use Revalidar e aplicar.",
            "MSI Afterburner is running. Restore defaults, close it, then validate and apply.",
            "MSI Afterburner está abierto. Restaura los valores, ciérralo y vuelve a validar."
        )));
    }
    Ok(())
}
fn profile(card: &dyn Adapter) -> Result<()> {
    check_controller()?;
    card.profile()?;
    thermal(card.temperature()?)
}
impl Adapter for Card<'_> {
    fn board(&self) -> &Board {
        &self.board
    }
    fn levels(&self) -> Result<Vec<u32>> {
        let (low, stock, high) = self.bounds()?;
        self.draw(&mut 0)?;
        plan(low, stock, high)
    }
    fn temperature(&self) -> Result<u32> {
        Card::temperature(self)
    }
    fn profile(&self) -> Result<()> {
        self.check_profile()?;
        if self.clock()?.value != 0 || self.offset(true)?.value != 0 {
            return Err(changed());
        }
        Ok(())
    }
    fn combined_profile(&self) -> Result<()> {
        self.check_memory_ceiling(self.offset(true)?.value)
    }
    fn sample(&self, window: &mut Window) -> Result<(f64, bool)> {
        Ok((self.draw(&mut window.last)?, self.loaded()?))
    }
}
pub(in crate::performance::gpu) fn limits(card: &dyn Adapter) -> Result<Vec<u32>> {
    profile(card)?;
    let levels = card.levels()?;
    validate(&levels, card.requested()?, card.enforced()?)?;
    Ok(levels)
}
fn validate(levels: &[u32], requested: u32, enforced: u32) -> Result<()> {
    if !(2..=LEVELS + 1).contains(&levels.len())
        || levels.last() == Some(&0)
        || levels.windows(2).any(|w| w[0] <= w[1])
        || u64::from(*levels.last().unwrap()) * 5 < u64::from(levels[0]) * 4
    {
        return Err(io::ErrorKind::Unsupported.into());
    }
    if requested != levels[0] || enforced != levels[0] {
        return Err(Error::other(tr!(
            "Restaure o limite de potência original.",
            "Restore the default power limit.",
            "Restaura el límite de potencia original."
        )));
    }
    Ok(())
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
        let requested = self.gpu.requested()?;
        let enforced = self.gpu.enforced()?;
        if requested != self.current || enforced != self.current {
            return Err(Error::other(format!(
                "GPU • limite divergente • esperado {}, solicitado {requested}, efetivo {enforced}",
                self.current
            )));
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
        // NVML exposes the request before firmware finishes enforcing it.
        // Pause the workload. Only the old applied limit may still be present.
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(100));
            if self.gpu.requested()? != next {
                return Err(changed());
            }
            let applied = self.gpu.enforced()?;
            if applied == next {
                break;
            }
            #[cfg(test)]
            println!("settling power {applied} -> {next}");
            if applied != self.current {
                return Err(Error::other(format!(
                    "GPU • limite efetivo inesperado {applied} • solicitado {next}"
                )));
            }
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
    fn rejection(self, reference: Self) -> Option<usize> {
        if !self.rate.is_finite() || self.rate < reference.rate * 0.95 {
            Some(LOW_RATE)
        } else if !self.watts.is_finite() || self.watts > reference.watts * 0.98 {
            Some(HIGH_DRAW)
        } else if self.score() < reference.score() * 1.02 {
            Some(LOW_EFFICIENCY)
        } else {
            None
        }
    }
}
fn check_scan_temperature(card: &dyn Adapter) -> Result<u32> {
    let t = card.temperature()?;
    thermal(t)?;
    if t >= 72 {
        return Err(Error::other(format!("GPU • {t} °C ≥ 72 °C")));
    }
    Ok(t)
}
fn monitor(card: &dyn Adapter, boost: Option<&mut Boost<'_>>, scanning: bool) -> Result<u32> {
    let t = if scanning {
        check_scan_temperature(card)?
    } else {
        let t = card.temperature()?;
        thermal(t)?;
        t
    };
    if let Some(b) = boost {
        b.check(t)?;
    }
    Ok(t)
}
fn verify_profile(card: &dyn Adapter, combined: bool) -> Result<()> {
    if combined {
        check_controller()?;
        card.combined_profile()
    } else {
        profile(card)
    }
}
fn measure(
    w: &Worker,
    card: &dyn Adapter,
    guard: &Guard<'_>,
    load: &mut Load,
    mut boost: Option<&mut Boost<'_>>,
) -> Result<Option<Sample>> {
    let mut window = card.begin()?;
    // A combined OC needs twelve consecutive loaded observations like the
    // standalone OC sweep. Use an odd sample count for a single median.
    let count_needed = if boost.is_some() { 13 } else { 5 };
    let mut rates = vec![0.; count_needed];
    let mut watts = vec![0.; count_needed];
    #[cfg(test)]
    let mut peak = 0;
    // Discard two seconds for clocks and power readings to settle.
    for second in 0..count_needed + 2 {
        let start = Instant::now();
        let mut count = 0;
        for _ in 0..4 {
            if w.stopped(0) {
                return Ok(None);
            }
            guard.verify()?;
            let _temperature = monitor(card, boost.as_deref_mut(), true)?;
            if boost.is_some() {
                load.memory_check()?;
            }
            #[cfg(test)]
            {
                peak = peak.max(_temperature);
            }
            let tick = Instant::now();
            while tick.elapsed() < Duration::from_millis(250) {
                load.power_batch()?;
                count += 1;
            }
        }
        let rate = f64::from(count) / start.elapsed().as_secs_f64();
        let (draw, loaded) = card.sample(&mut window)?;
        if !draw.is_finite() || !(0.001..=2000.).contains(&draw) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        verify_profile(card, boost.is_some())?;
        if second >= 2 {
            if !loaded {
                return Err(Error::other("GPU • carga insuficiente para comparar"));
            }
            rates[second - 2] = rate;
            watts[second - 2] = draw;
        }
    }
    rates.sort_by(f64::total_cmp);
    watts.sort_by(f64::total_cmp);
    let sample = Sample {
        rate: rates[count_needed / 2],
        watts: watts[count_needed / 2],
    };
    #[cfg(test)]
    println!("limit={} peak={peak}C {sample:?}", guard.current);

    Ok(Some(sample))
}
fn apply(
    w: &Worker,
    card: &dyn Adapter,
    g: &mut Guard<'_>,
    mut boost: Option<&mut Boost<'_>>,
    i: usize,
) -> Result<bool> {
    if w.stopped(0) {
        return Ok(false);
    }
    verify_profile(card, boost.is_some())?;
    monitor(card, boost.as_deref_mut(), true)?;
    if w.stopped(0) {
        return Ok(false);
    }
    if let Some(b) = boost {
        b.apply(w, card, g, i)?;
    } else {
        g.apply(i)?;
    }
    Ok(!w.stopped(0))
}
fn scan(
    w: &Worker,
    card: &dyn Adapter,
    g: &mut Guard<'_>,
    mut boost: Option<&mut Boost<'_>>,
) -> Result<()> {
    if w.stopped(0) {
        return Ok(());
    }
    let mode = if boost.is_some() {
        Mode::Combined
    } else {
        Mode::Efficiency
    };
    let end = w.verify_replay(
        card.board(),
        mode,
        boost.is_some() && card.memory_bytes(),
        &g.levels,
    )?;
    let mut load = Load::new(card.board())?;
    w.signals.send(BASE)?;
    let Some(reference) = measure(w, card, g, &mut load, boost.as_deref_mut())? else {
        return Ok(());
    };
    let mut best = None;
    let mut score = reference.score();
    for i in 1..=end {
        if !apply(w, card, g, boost.as_deref_mut(), i)? {
            return Ok(());
        }
        w.signals.send(BASE + i)?;
        let Some(sample) = measure(w, card, g, &mut load, boost.as_deref_mut())? else {
            return Ok(());
        };
        // Replay can only select the saved stage. Lower steps still undergo
        // full load, memory and thermal checks before increasing the clocks.
        if w.replay.is_some() && i != end {
            continue;
        }
        if let Some(reason) = sample.rejection(reference) {
            if w.replay.is_some() {
                w.signals.send(reason)?;
            }
        } else if sample.score() > score {
            best = Some(i);
            score = sample.score();
        }
    }
    let Some(i) = best else { return Ok(()) };
    if !apply(w, card, g, boost.as_deref_mut(), i)? {
        return Ok(());
    }
    w.signals.send(CHOSEN + i)?;
    let Some(recheck) = measure(w, card, g, &mut load, boost.as_deref_mut())? else {
        return Ok(());
    };
    if let Some(reason) = recheck.rejection(reference) {
        w.signals.send(reason)?;
        return Ok(());
    }
    drop(load);
    g.verify()?;
    monitor(card, boost.as_deref_mut(), true)?;
    if w.stopped(0) {
        return Ok(());
    }
    w.active()?;
    while !w.stopped(500) {
        g.verify()?;
        verify_profile(card, boost.is_some())?;
        if boost.is_some() {
            monitor(card, boost.as_deref_mut(), false)?;
        }
    }
    Ok(())
}

pub(in crate::performance::gpu) fn run(w: &Worker, card: &dyn Adapter) -> Result<()> {
    let levels = limits(card)?;
    let end = w.verify_replay(card.board(), Mode::Efficiency, false, &levels)?;
    let range = if card.board().uuid.starts_with("ADLX-") {
        format!("{}% a 100% do limite de fábrica", levels[end])
    } else {
        format!(
            "{:.1} a {:.1} W",
            levels[end] as f64 / 1000.,
            levels[0] as f64 / 1000.
        )
    };
    let waiver = if card.board().uuid.starts_with("IGCL-") {
        "\nA confirmação também aceita os riscos de ajuste da Intel, incluindo perda de dados, danos e possível perda de garantia."
    } else {
        ""
    };
    admin::confirm(&format!(
        "{}{} • Eficiência automática\nTeste Direct3D entre {range}. Pode reduzir desempenho e causar instabilidade. Salve o trabalho. O ajuste vale até parar ou sair.{waiver}",
        w.replay_notice(),
        card.board().label()
    ))?;
    if w.stopped(0) {
        return Ok(());
    }
    card.authorize()?;
    execute(w, card, levels)
}
fn execute(w: &Worker, card: &dyn Adapter, levels: Vec<u32>) -> Result<()> {
    check_scan_temperature(card)?;
    if limits(card)? != levels {
        return Err(changed());
    }
    let mut g = Guard {
        gpu: card,
        current: levels[0],
        levels,
        pending: None,
    };
    let result = scan(w, card, &mut g, None);
    for _ in 0..3 {
        if g.restore().is_ok() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(Error::other(
        "Não foi possível confirmar a restauração do limite de potência. Confira o driver da GPU.",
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
    fn reject_unsafe_or_external_limits() {
        for invalid in [
            &[][..],
            &[100],
            &[100, 0],
            &[100, 79],
            &[100, 95, 95],
            &[100, 95, 96],
            &[100, 99, 98, 97, 96, 95],
        ] {
            assert!(validate(invalid, 100, 100).is_err());
        }
        for (base, next) in [(100, 80), (15000, 14000)] {
            assert!(validate(&[base, next], base, base).is_ok());
            assert!(validate(&[base, next], next, base).is_err());
            assert!(validate(&[base, next], base, next).is_err());
        }
    }
    #[test]
    fn interrupted_session_restores_native_units() {
        for (base, next) in [(100, 95), (15000, 14000)] {
            let gpu = Mock(Cell::new(base));
            {
                let mut g = Guard {
                    gpu: &gpu,
                    levels: vec![base, next],
                    current: base,
                    pending: None,
                };
                g.apply(1).unwrap();
                assert_eq!(gpu.0.get(), next);
            }
            assert_eq!(gpu.0.get(), base);
        }
    }
    #[test]
    fn small_adapters_use_native_steps() {
        assert_eq!(
            steps(8000, 15000, 25000, 1000).unwrap(),
            [15000, 14000, 13000, 12000]
        );
        assert_eq!(steps(87, 100, 120, 1).unwrap(), [100, 95, 90]);
        assert_eq!(steps(80, 100, 110, 4).unwrap(), [100, 96, 92, 88, 80]);
        assert!(steps(80, 100, 110, 0).is_err());
        assert!(steps(80, 100, 110, 25).is_err());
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
        assert_eq!(
            Sample {
                rate: 96.,
                watts: 90.
            }
            .rejection(a),
            None
        );
        assert_eq!(
            Sample {
                rate: 94.,
                watts: 80.
            }
            .rejection(a),
            Some(LOW_RATE)
        );
        assert_eq!(
            Sample {
                rate: 100.,
                watts: 99.
            }
            .rejection(a),
            Some(HIGH_DRAW)
        );
        assert_eq!(
            Sample {
                rate: 95.,
                watts: 96.
            }
            .rejection(a),
            Some(LOW_EFFICIENCY)
        );
        assert_eq!(
            Sample {
                rate: 95.,
                watts: 90.
            }
            .rejection(a),
            None
        );
        assert_eq!(
            Sample {
                rate: 100.,
                watts: 98.
            }
            .rejection(a),
            None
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
