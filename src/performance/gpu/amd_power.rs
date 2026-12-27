//! ADLX power tuning is relative to factory power. Do not infer a wattage
//! from a percentage or touch the system-wide CPU/APU power controls.
use super::super::{geforce::efficiency, nvml};
use super::*;
use std::io::{self, Error};

pub(super) struct Radeon<'a> {
    board: nvml::Board,
    gpu: &'a Owned<IADLXGPU>,
    services: &'a Owned<IADLXGPUTuningServices>,
    power: Owned<IADLXManualPowerTuning>,
    perf: Owned<IADLXPerformanceMonitoringServices>,
    baseline: i32,
    limits: Vec<u32>,
}
fn schedule(base: i32, min: i32, max: i32, step: i32) -> io::Result<Vec<u32>> {
    // Accept a zero-based delta or an absolute 100% factory setting only.
    if !matches!(base, 0 | 100)
        || step <= 0
        || min >= base
        || max < base
        || min < base - 100
        || (base - min) % step != 0
    {
        return Err(io::ErrorKind::Unsupported.into());
    }
    efficiency::steps((100 + min - base).max(1) as u32, 100, 100, step as u32)
}
fn status(code: i32) -> io::Result<()> {
    check(code).map_err(Error::other)
}
impl<'a> Radeon<'a> {
    pub(super) fn open(
        helper: &AdlxHelper,
        gpu: &'a Owned<IADLXGPU>,
        services: &'a Owned<IADLXGPUTuningServices>,
        name: &str,
    ) -> Result<Self> {
        // All references belong to this ADLX worker thread. The borrowed
        // GPU and service outlive the queried power and metrics interfaces.
        unsafe {
            let (g, s) = (gpu.0, services.0);
            let svc = &*(*s).pVtbl;
            let mut supported = 0;
            check((svc.IsSupportedManualPowerTuning)(s, g, &mut supported))?;
            if supported == 0 {
                return Err("ADLX • potência".into());
            }
            let mut factory = 0;
            check((svc.IsAtFactory)(s, g, &mut factory))?;
            if factory == 0 {
                return Err("ADLX • perfil externo".into());
            }
            let iid3 = iid::wide("IADLXGPU3");
            let gpu3 = acquire!(IADLXGPU3, |out: *mut *mut IADLXGPU3| ((*(*g).pVtbl)
                .QueryInterface)(
                g,
                iid3.as_ptr(),
                out.cast()
            ));
            // ADLX_LUID is the Windows LUID: low unsigned and high signed DWORD.
            let mut luid = [0u32; 2];
            check(((*(*gpu3.0).pVtbl).LUID)(gpu3.0, luid.as_mut_ptr().cast()))?;
            if luid == [0, 0] {
                return Err("ADLX • LUID".into());
            }
            let raw = acquire!(IADLXInterface, |out| (svc.GetManualPowerTuning)(s, g, out));
            let id = iid::wide("IADLXManualPowerTuning");
            let power = acquire!(
                IADLXManualPowerTuning,
                |out: *mut *mut IADLXManualPowerTuning| ((*(*raw.0).pVtbl).QueryInterface)(
                    raw.0,
                    id.as_ptr(),
                    out.cast()
                )
            );
            let api = &*(*power.0).pVtbl;
            let mut range = ADLX_IntRange {
                minValue: 0,
                maxValue: 0,
                step: 0,
            };
            let mut baseline = 0;
            check((api.GetPowerLimitRange)(power.0, &mut range))?;
            check((api.GetPowerLimit)(power.0, &mut baseline))?;
            let limits = schedule(baseline, range.minValue, range.maxValue, range.step)
                .map_err(|e| e.to_string())?;
            let sys = helper.system_services();
            let perf = acquire!(IADLXPerformanceMonitoringServices, |out| ((*(*sys).pVtbl)
                .GetPerformanceMonitoringServices)(
                sys, out
            ));
            let caps = acquire!(IADLXGPUMetricsSupport, |out| ((*(*perf.0).pVtbl)
                .GetSupportedGPUMetrics)(
                perf.0, g, out
            ));
            let c = &*(*caps.0).pVtbl;
            for query in [
                c.IsSupportedGPUTemperature,
                c.IsSupportedGPUUsage,
                c.IsSupportedGPUPower,
            ] {
                let mut yes = 0;
                check(query(caps.0, &mut yes))?;
                if yes == 0 {
                    return Err("ADLX • telemetria".into());
                }
            }
            let board = nvml::Board {
                name: name.to_string(),
                uuid: format!("ADLX-{:08x}{:08x}", luid[1], luid[0]),
                bus: luid[0],
                slot: luid[1],
            };
            Ok(Self {
                board,
                gpu,
                services,
                power,
                perf,
                baseline,
                limits,
            })
        }
    }
    fn metrics(&self) -> Result<Owned<IADLXGPUMetrics>> {
        unsafe {
            Ok(acquire!(IADLXGPUMetrics, |out| ((*(*self.perf.0).pVtbl)
                .GetCurrentGPUMetrics)(
                self.perf.0,
                self.gpu.0,
                out
            )))
        }
    }
}
impl efficiency::Power for Radeon<'_> {
    fn requested(&self) -> io::Result<u32> {
        let mut raw = 0;
        unsafe {
            status(((*(*self.power.0).pVtbl).GetPowerLimit)(
                self.power.0,
                &mut raw,
            ))?
        }
        let percent = i64::from(raw) - i64::from(self.baseline) + 100;
        u32::try_from(percent).map_err(Error::other)
    }
    fn enforced(&self) -> io::Result<u32> {
        self.requested()
    }
    fn write(&self, limit: u32) -> io::Result<()> {
        if !self.limits.contains(&limit) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let raw = self.baseline + limit as i32 - 100;
        unsafe { status(((*(*self.power.0).pVtbl).SetPowerLimit)(self.power.0, raw)) }
    }
}
impl efficiency::Adapter for Radeon<'_> {
    fn board(&self) -> &nvml::Board {
        &self.board
    }
    fn levels(&self) -> io::Result<Vec<u32>> {
        let mut factory = 0;
        let svc = self.services.0;
        unsafe { status(((*(*svc).pVtbl).IsAtFactory)(svc, self.gpu.0, &mut factory))? }
        if factory == 0 {
            return Err(Error::other("ADLX • perfil externo"));
        }
        self.sample(&mut efficiency::Window::default())?;
        Ok(self.limits.clone())
    }
    fn temperature(&self) -> io::Result<u32> {
        let m = self.metrics().map_err(Error::other)?;
        let mut t = 0.;
        unsafe { status(((*(*m.0).pVtbl).GPUTemperature)(m.0, &mut t))? }
        if !t.is_finite() || t < 1. {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(t.ceil() as u32)
    }
    fn profile(&self) -> io::Result<()> {
        Ok(())
    }
    fn sample(&self, w: &mut efficiency::Window) -> io::Result<(f64, bool)> {
        let m = self.metrics().map_err(Error::other)?;
        let (mut ts, mut watts, mut load) = (0, 0., 0.);
        unsafe {
            let api = &*(*m.0).pVtbl;
            status((api.TimeStamp)(m.0, &mut ts))?;
            status((api.GPUPower)(m.0, &mut watts))?;
            status((api.GPUUsage)(m.0, &mut load))?;
        }
        if ts <= 0
            || ts as u64 <= w.last
            || !(0.0..=100.).contains(&load)
            || !(0.001..=2000.).contains(&watts)
        {
            return Err(Error::other("ADLX • leitura inválida ou desatualizada"));
        }
        w.last = ts as u64;
        Ok((watts, load >= 50.))
    }
}
#[test]
fn relative_and_absolute_factory_limits() {
    for base in [0, 100] {
        assert_eq!(
            schedule(base, base - 12, base + 10, 1).unwrap(),
            [100, 95, 90]
        );
        assert_eq!(
            schedule(base, base - 20, base + 10, 10).unwrap(),
            [100, 90, 80]
        );
    }
    assert!(schedule(90, 70, 100, 1).is_err());
    assert!(schedule(0, 0, 50, 1).is_err());
    assert!(schedule(100, 80, 120, 0).is_err());
}
