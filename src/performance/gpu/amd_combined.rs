//! Manual ADLX controls only. One-click profiles cannot be stacked.
use super::super::{
    geforce::{Control, Fans, combined::Setup},
    nvml::Clock,
};
use super::*;
use std::io::{self, Error};

struct Frequency<T> {
    handle: Owned<T>,
    get: unsafe extern "system" fn(*mut T, *mut i32) -> i32,
    set: unsafe extern "system" fn(*mut T, i32) -> i32,
    base: i32,
    cap: i32,
}
fn headroom(base: i32, range: ADLX_IntRange) -> Result<i32> {
    if range.step <= 0
        || 15 % range.step != 0
        || !(0..=100_000).contains(&base)
        || range.minValue > base
        || range.maxValue < base + 15
        || (i64::from(base) - i64::from(range.minValue)) % i64::from(range.step) != 0
    {
        return Err("ADLX • faixa incompatível".into());
    }
    Ok((range.maxValue - base).min(60) / 15 * 15)
}
impl<T> Frequency<T> {
    fn new(
        handle: Owned<T>,
        bounds: unsafe extern "system" fn(*mut T, *mut ADLX_IntRange) -> i32,
        get: unsafe extern "system" fn(*mut T, *mut i32) -> i32,
        set: unsafe extern "system" fn(*mut T, i32) -> i32,
    ) -> Result<Self> {
        let mut range = ADLX_IntRange {
            minValue: 0,
            maxValue: 0,
            step: 0,
        };
        let mut base = 0;
        unsafe {
            check(bounds(handle.0, &mut range))?;
            check(get(handle.0, &mut base))?;
        }
        Ok(Self {
            handle,
            get,
            set,
            base,
            cap: headroom(base, range)?,
        })
    }
}
impl<T> Control for Frequency<T> {
    fn read(&self) -> io::Result<Clock> {
        let mut raw = 0;
        unsafe {
            check((self.get)(self.handle.0, &mut raw)).map_err(Error::other)?;
        }
        let mut c = Clock::default();
        c.max = self.cap;
        c.value = raw
            .checked_sub(self.base)
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(c)
    }
    fn set(&self, delta: i32) -> io::Result<()> {
        if !(0..=self.cap).contains(&delta) || delta % 15 != 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        unsafe { check((self.set)(self.handle.0, self.base + delta)).map_err(Error::other) }
    }
}
pub(super) struct Clocks {
    core: Frequency<IADLXManualGraphicsTuning2>,
    memory: Frequency<IADLXManualVRAMTuning2>,
}
impl Clocks {
    pub(super) fn open(
        gpu: &Owned<IADLXGPU>,
        services: &Owned<IADLXGPUTuningServices>,
    ) -> Result<Self> {
        unsafe {
            let s = services.0;
            let v = &*(*s).pVtbl;
            for query in [v.IsSupportedManualGFXTuning, v.IsSupportedManualVRAMTuning] {
                let mut yes = 0;
                check(query(s, gpu.0, &mut yes))?;
                if yes == 0 {
                    return Err("ADLX • clocks".into());
                }
            }
            let raw = acquire!(IADLXInterface, |out| (v.GetManualGFXTuning)(s, gpu.0, out));
            let iid = iid::wide("IADLXManualGraphicsTuning2");
            let gfx = acquire!(
                IADLXManualGraphicsTuning2,
                |out: *mut *mut IADLXManualGraphicsTuning2| ((*(*raw.0).pVtbl).QueryInterface)(
                    raw.0,
                    iid.as_ptr(),
                    out.cast()
                )
            );
            let f = &*(*gfx.0).pVtbl;
            let core = Frequency::new(
                gfx,
                f.GetGPUMaxFrequencyRange,
                f.GetGPUMaxFrequency,
                f.SetGPUMaxFrequency,
            )?;
            let raw = acquire!(IADLXInterface, |out| (v.GetManualVRAMTuning)(s, gpu.0, out));
            let iid = iid::wide("IADLXManualVRAMTuning2");
            let mem = acquire!(
                IADLXManualVRAMTuning2,
                |out: *mut *mut IADLXManualVRAMTuning2| ((*(*raw.0).pVtbl).QueryInterface)(
                    raw.0,
                    iid.as_ptr(),
                    out.cast()
                )
            );
            let f = &*(*mem.0).pVtbl;
            let memory = Frequency::new(
                mem,
                f.GetMaxVRAMFrequencyRange,
                f.GetMaxVRAMFrequency,
                f.SetMaxVRAMFrequency,
            )?;
            if memory.base == 0 {
                return Err("ADLX • VRAM".into());
            }
            Ok(Self { core, memory })
        }
    }
    pub(super) fn setup<'a>(
        &'a self,
        card: &'a power::Radeon<'_>,
        fan: &'a Floor<'_>,
    ) -> Setup<'a> {
        Setup {
            card,
            core: &self.core,
            memory: &self.memory,
            fans: fan,
        }
    }
}
pub(super) struct Floor<'a>(pub &'a (Owned<IADLXManualFanTuning>, i32, i32));
impl Fans for Floor<'_> {
    fn count(&self) -> io::Result<u32> {
        Ok(1)
    }
    fn state(&self, index: u32) -> io::Result<(bool, u32)> {
        let (fan, base, _) = self.0;
        if index != 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut value = 0;
        unsafe {
            check(((*(*fan.0).pVtbl).GetMinFanSpeed)(fan.0, &mut value)).map_err(Error::other)?;
        }
        Ok((value == *base, value.try_into().map_err(Error::other)?))
    }
    fn target(&self, current: u32, _: u32) -> io::Result<u32> {
        // Leave temperature-dependent fan ramping to the driver's curve.
        Ok(current.max(self.0.2 as u32))
    }
    fn set_speed(&self, index: u32, speed: Option<u32>) -> io::Result<()> {
        let (fan, base, next) = self.0;
        if index != 0 || speed.is_some_and(|n| n != *next as u32) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let target = if speed.is_some() { *next } else { *base };
        unsafe { check(((*(*fan.0).pVtbl).SetMinFanSpeed)(fan.0, target)).map_err(Error::other) }
    }
}
#[test]
fn adlx_headroom_requires_aligned_reversible_steps() {
    let range = |low, high, step| ADLX_IntRange {
        minValue: low,
        maxValue: high,
        step,
    };
    assert_eq!(headroom(0, range(-200, 200, 5)).unwrap(), 60);
    assert_eq!(headroom(2000, range(1800, 2040, 1)).unwrap(), 30);
    assert!(headroom(2000, range(1800, 2010, 1)).is_err());
    assert!(headroom(2000, range(1800, 2040, 10)).is_err());
    assert!(headroom(2000, range(1801, 2040, 5)).is_err());
}
