use super::*;
use std::ffi::c_void;
type Handle = *mut c_void;
#[repr(C)]
struct Id {
    lo: u32,
    hi: u32,
    name: [u8; 100],
}
unsafe extern "C" {
    fn tr_intel_open(index: u32, id: *mut Id, total: *mut u32) -> Handle;
    fn tr_intel_extra(h: Handle, mode: i32, current: *mut i32, max: *mut i32) -> i32;
    fn tr_intel_bytes(h: Handle) -> i32;
    fn tr_intel_prepare(h: Handle, mode: i32) -> i32;
    fn tr_intel_adjust(h: Handle, mode: i32, value: i32) -> i32;
    fn tr_intel_fans(h: Handle) -> u32;
    fn tr_intel_policy(h: Handle, index: u32, speed: *mut i32) -> i32;
    fn tr_intel_fan_set(h: Handle, index: u32, speed: u32) -> i32;
    fn tr_intel_close(h: Handle);
    fn tr_intel_read(h: Handle, current: *mut i32, max: *mut i32) -> i32;
    fn tr_intel_accept(h: Handle) -> i32;
    fn tr_intel_set(h: Handle, mhz: i32) -> i32;
    fn tr_intel_sample(h: Handle, out: *mut f64) -> i32;
}
pub(super) struct Intel {
    h: Handle,
    pub board: Board,
}
impl Drop for Intel {
    fn drop(&mut self) {
        unsafe { tr_intel_close(self.h) }
    }
}
fn ok(code: i32) -> Result<()> {
    if code == 1 {
        Ok(())
    } else {
        Err(Error::other(
            "Intel IGCL • controle ou telemetria indisponível",
        ))
    }
}
impl Fans for Intel {
    fn count(&self) -> Result<u32> {
        Ok(unsafe { tr_intel_fans(self.h) })
    }
    fn state(&self, i: u32) -> Result<(bool, u32)> {
        let mut speed = 0;
        let policy = unsafe { tr_intel_policy(self.h, i, &mut speed) };
        if !(1..=2).contains(&policy) || !(0..=100).contains(&speed) {
            return Err(changed());
        }
        Ok((policy == 1, speed as u32))
    }
    fn set_speed(&self, i: u32, value: Option<u32>) -> Result<()> {
        ok(unsafe { tr_intel_fan_set(self.h, i, value.unwrap_or(0)) })
    }
}
struct Adjustment<'a>(&'a Intel, Mode);
impl Control for Adjustment<'_> {
    fn read(&self) -> Result<Clock> {
        let mut c = Clock::default();
        ok(unsafe {
            if self.1 == Mode::Core {
                tr_intel_read(self.0.h, &mut c.value, &mut c.max)
            } else {
                tr_intel_extra(self.0.h, self.1 as i32, &mut c.value, &mut c.max)
            }
        })?;
        Ok(c)
    }
    fn set(&self, mhz: i32) -> Result<()> {
        if self.1 == Mode::Core {
            return ok(unsafe { tr_intel_set(self.0.h, mhz) });
        }
        let code = unsafe { tr_intel_adjust(self.0.h, self.1 as i32, mhz) };
        if code < 0 {
            return Err(Error::other(
                "IGCL • ajuste adiado pelo driver. Confira a VRAM no software Intel antes de reiniciar. Restauração não confirmada.",
            ));
        }
        ok(code)
    }
}
fn load_ratio(previous: [f64; 3], now: [f64; 3]) -> bool {
    let dt = now[1] - previous[1];
    dt > 0. && dt <= 3. && (0.5..=1.01).contains(&((now[2] - previous[2]) / dt))
}
impl Intel {
    pub fn cards() -> impl Iterator<Item = Intel> {
        let mut total = 1;
        (0..16).filter_map(move |index| {
            if index >= total {
                return None;
            }
            let mut id = Id {
                lo: 0,
                hi: 0,
                name: [0; 100],
            };
            let h = unsafe { tr_intel_open(index, &mut id, &mut total) };
            if h.is_null() {
                return None;
            }
            let n = id.name.iter().position(|&x| x == 0).unwrap_or(100);
            Some(Intel {
                h,
                board: Board {
                    name: String::from_utf8_lossy(&id.name[..n]).into_owned(),
                    uuid: format!("IGCL-{:08x}{:08x}", id.hi, id.lo),
                    bus: id.lo,
                    slot: id.hi,
                },
            })
        })
    }
    fn sample(&self) -> Result<[f64; 3]> {
        let mut sample = [0.; 3];
        ok(unsafe { tr_intel_sample(self.h, sample.as_mut_ptr()) })?;
        thermal(sample[0].ceil() as u32)?;
        Ok(sample)
    }
    pub fn bytes(&self) -> bool {
        unsafe { tr_intel_bytes(self.h) != 0 }
    }
    pub fn cap(&self, mode: Mode) -> Result<i32> {
        if crate::cache::processes()?.contains("msiafterburner") {
            return Err(Error::other("Feche o MSI Afterburner."));
        }
        if self.sample()?[0] >= 72. {
            return Err(Error::other("Intel ≥ 72 °C"));
        }
        if mode == Mode::Fan {
            return fan_cap(self);
        }
        limit(Adjustment(self, mode).read()?)
    }
    pub(super) fn combined_cap(&self) -> Result<i32> {
        let plan = combined::Setup {
            card: self,
            core: &Adjustment(self, Mode::Core),
            memory: &Adjustment(self, Mode::Memory),
            fans: self,
        }
        .plan()?;
        Ok((plan.len() - 1) as i32 * STEP)
    }
    pub(super) fn combined(&self, w: &Worker) -> Result<()> {
        self.combined_cap()?;
        // Freeze the native memory units and reference before any writes.
        ok(unsafe { tr_intel_prepare(self.h, Mode::Memory as i32) })?;
        combined::Setup {
            card: self,
            core: &Adjustment(self, Mode::Core),
            memory: &Adjustment(self, Mode::Memory),
            fans: self,
        }
        .run(w)
    }
    pub fn run(&self, w: &Worker, mode: Mode) -> Result<()> {
        let cap = self.cap(mode)?;
        let title = setting(mode, cap, true, self.bytes());
        admin::confirm(&format!(
            "{} • Intel IGCL\nAceitar os riscos de {title}? Se a VRAM exigir reinício, um ajuste pode ficar pendente. Pode haver instabilidade, perda de dados, danos permanentes e perda de garantia. Desative outros perfis e salve o trabalho.",
            self.board.label()
        ))?;
        if w.stopped(0) {
            return Ok(());
        }
        if mode == Mode::Fan {
            return fans(w, self, || Ok(self.sample()?[0].ceil() as u32));
        }
        let mut load = Some(Load::new(&self.board)?);
        if self.cap(mode)? != cap {
            return Err(changed());
        }
        ok(unsafe { tr_intel_accept(self.h) })?;
        if mode != Mode::Core {
            ok(unsafe { tr_intel_prepare(self.h, mode as i32) })?
        }
        let control = Adjustment(self, mode);
        let mut prev = self.sample()?;
        let mut s = Session {
            gpu: &control,
            current: 0,
            previous: 0,
        };
        let result = w.sweep(
            &mut s,
            cap,
            || Ok(self.sample()?[0].ceil() as u32),
            || {
                let now = self.sample()?;
                let loaded = load_ratio(prev, now);
                prev = now;
                Ok(loaded)
            },
            |running| {
                if running {
                    if mode == Mode::Memory {
                        load.as_mut()
                            .ok_or(io::ErrorKind::NotConnected)?
                            .memory_check()?
                    }
                    let start = Instant::now();
                    while start.elapsed() < Duration::from_millis(250) {
                        load.as_mut().ok_or(io::ErrorKind::NotConnected)?.batch()?
                    }
                } else {
                    load.take();
                }
                Ok(())
            },
        );
        finish(s, result)
    }
}
#[test]
fn counters_require_monotonic_time_and_load() {
    let a = [50., 10., 5.];
    assert!(load_ratio(a, [51., 11., 5.8]));
    for b in [a, [50., 11., 5.1], [50., 9., 4.], [50., 11., 7.]] {
        assert!(!load_ratio(a, b))
    }
}

#[test]
fn native_stage_validation() {
    unsafe extern "C" {
        fn tr_stage(
            base: f64,
            low: f64,
            high: f64,
            step: f64,
            delta: f64,
            value: f64,
            current: *mut i32,
            cap: *mut i32,
        ) -> i32;
    }
    let evaluate = |base, lo, hi, step, delta, value| {
        let (mut cur, mut max) = (0, 0);
        (unsafe { tr_stage(base, lo, hi, step, delta, value, &mut cur, &mut max) } == 1)
            .then_some((cur, max))
    };
    assert_eq!(evaluate(0., -10., 0., 1., -5., -5.), Some((15, 30)));
    assert_eq!(
        evaluate(0., -0.05, 0., 0.001, -0.005, -0.015),
        Some((45, 60))
    );
    assert_eq!(evaluate(0., 0., 50., 1., -5., 0.), None);
    assert_eq!(evaluate(18., 16., 20., 0.05, 0.05, 18.1), Some((30, 60)));
    assert_eq!(
        evaluate(18000., 16000., 18150., 50., 50., 18050.),
        Some((15, 45))
    );
    assert_eq!(evaluate(18., 16., 20., 0.1, 0.05, 18.), None);
    assert_eq!(evaluate(18., 16., 20., 0.05, 0.05, 18.011), None);
    assert_eq!(evaluate(18., 16., 20., 0.05, 0.05, f64::NAN), None);
}

unsafe extern "C" {
    fn tr_intel_power_read(h: Handle, out: *mut u32) -> i32;
    fn tr_intel_power_set(h: Handle, mw: u32) -> i32;
    fn tr_intel_stock_offsets(h: Handle, combined: i32) -> i32;
    fn tr_intel_energy(h: Handle, out: *mut f64) -> i32;
}
impl Intel {
    fn power_info(&self) -> Result<[u32; 5]> {
        let mut values = [0; 5];
        ok(unsafe { tr_intel_power_read(self.h, values.as_mut_ptr()) })?;
        Ok(values)
    }
    fn energy(&self) -> Result<[f64; 3]> {
        let mut values = [0.; 3];
        ok(unsafe { tr_intel_energy(self.h, values.as_mut_ptr()) })?;
        Ok(values)
    }
}
fn energy_delta(prev: [f64; 3], next: [f64; 3]) -> Result<(f64, bool)> {
    let dt = next[0] - prev[0];
    let busy = next[1] - prev[1];
    let joules = next[2] - prev[2];
    if !(dt > 0.
        && dt <= 3.
        && busy >= 0.
        && busy <= dt * 1.01
        && joules > 0.
        && joules.is_finite())
    {
        return Err(Error::other("IGCL • contadores de energia inválidos"));
    }
    Ok((joules / dt, busy >= 0.5 * dt))
}
impl efficiency::Power for Intel {
    fn requested(&self) -> Result<u32> {
        Ok(self.power_info()?[4])
    }
    fn enforced(&self) -> Result<u32> {
        self.requested()
    }
    fn write(&self, limit: u32) -> Result<()> {
        ok(unsafe { tr_intel_power_set(self.h, limit) })
    }
}
impl efficiency::Adapter for Intel {
    fn board(&self) -> &Board {
        &self.board
    }
    fn levels(&self) -> Result<Vec<u32>> {
        let [min, base, max, step, _] = self.power_info()?;
        if step == 0 || min > base || !(base - min).is_multiple_of(step) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        self.energy()?;
        efficiency::steps(min.max(1), base, max, step)
    }
    fn temperature(&self) -> Result<u32> {
        Ok(self.sample()?[0].ceil() as u32)
    }
    fn profile(&self) -> Result<()> {
        ok(unsafe { tr_intel_stock_offsets(self.h, 0) })
    }
    fn memory_bytes(&self) -> bool {
        self.bytes()
    }
    fn combined_profile(&self) -> Result<()> {
        ok(unsafe { tr_intel_stock_offsets(self.h, 1) })
    }
    fn begin(&self) -> Result<efficiency::Window> {
        Ok(efficiency::Window {
            counters: Some(self.energy()?),
            last: 0,
        })
    }
    fn sample(&self, w: &mut efficiency::Window) -> Result<(f64, bool)> {
        let next = self.energy()?;
        let prev = w.counters.replace(next).ok_or(io::ErrorKind::InvalidData)?;
        energy_delta(prev, next)
    }
    fn authorize(&self) -> Result<()> {
        ok(unsafe { tr_intel_accept(self.h) })
    }
}

#[test]
fn igcl_energy_is_a_delta_in_joules_per_second() {
    let a = [10., 3., 200.];
    assert_eq!(energy_delta(a, [12., 4.5, 230.]).unwrap(), (15., true));
    assert_eq!(energy_delta(a, [11., 3.1, 300.]).unwrap(), (100., false));
    for b in [a, [12., 4., 100.], [11., 5., 300.], [11., 4., f64::NAN]] {
        assert!(energy_delta(a, b).is_err())
    }
}
