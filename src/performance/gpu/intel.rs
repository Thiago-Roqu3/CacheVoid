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
impl Control for Intel {
    fn read(&self) -> Result<Clock> {
        let mut c = Clock::default();
        ok(unsafe { tr_intel_read(self.h, &mut c.value, &mut c.max) })?;
        Ok(c)
    }
    fn set(&self, mhz: i32) -> Result<()> {
        ok(unsafe { tr_intel_set(self.h, mhz) })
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
    pub fn cap(&self) -> Result<i32> {
        if crate::cache::processes()?.contains("msiafterburner") {
            return Err(Error::other("Feche o MSI Afterburner."));
        }
        if self.sample()?[0] >= 72. {
            return Err(Error::other("Intel ≥ 72 °C"));
        }
        limit(self.read()?)
    }
    pub fn run(&self, w: &Worker) -> Result<()> {
        let cap = self.cap()?;
        admin::confirm(&format!(
            "{} • Intel IGCL\nAceitar o risco de overclock até +{cap} MHz? Pode haver instabilidade, perda de dados, danos permanentes e perda de garantia. Desative outros perfis e salve o trabalho.",
            self.board.label()
        ))?;
        if w.stopped(0) {
            return Ok(());
        }
        let mut load = Some(Load::new(&self.board)?);
        if self.cap()? != cap {
            return Err(changed());
        }
        ok(unsafe { tr_intel_accept(self.h) })?;
        let mut prev = self.sample()?;
        let mut s = Session {
            gpu: self,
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
