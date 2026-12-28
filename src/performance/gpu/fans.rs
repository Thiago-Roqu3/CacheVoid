// Only take over channels starting in firmware automatic mode.
// Never reduce the previous target. Track ownership per fan, including
// partial failures on multi-fan cards.
use super::*;
pub(in crate::performance::gpu) trait Fans {
    fn count(&self) -> Result<u32>;
    fn state(&self, index: u32) -> Result<(bool, u32)>;
    fn set_speed(&self, index: u32, speed: Option<u32>) -> Result<()>;
    // NVML and IGCL set a target percentage. ADLX raises a native floor.
    fn target(&self, value: u32, temp: u32) -> Result<u32> {
        if value > 100 {
            return Err(changed());
        }
        Ok(value.max(match temp {
            0..=59 => 75,
            60..=67 => 85,
            _ => 100,
        }))
    }
}
pub(super) fn fan_cap(f: &dyn Fans) -> Result<i32> {
    let n = f.count()?;
    if !(1..=8).contains(&n) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    for i in 0..n {
        let (auto, value) = f.state(i)?;
        f.target(value, 50)?;
        if !auto {
            return Err(changed());
        }
    }
    Ok(n as i32)
}
#[derive(Clone, Copy, Default)]
struct Target {
    last: Option<u32>,
    pending: Option<u32>,
}
pub(super) struct Guard<'a> {
    driver: &'a dyn Fans,
    targets: Vec<Target>,
}
impl<'a> Guard<'a> {
    pub(super) fn new(driver: &'a dyn Fans) -> Result<Self> {
        Ok(Self {
            driver,
            targets: vec![Target::default(); fan_cap(driver)? as usize],
        })
    }
    pub(super) fn update(&mut self, temp: u32) -> Result<()> {
        thermal(temp)?;
        for (i, t) in self.targets.iter_mut().enumerate() {
            let i = i as u32;
            let (auto, value) = self.driver.state(i)?;
            if auto != t.last.is_none() || t.last.is_some_and(|v| v != value) {
                return Err(changed());
            }
            let target = self.driver.target(value, temp)?;
            if target < value {
                return Err(changed());
            }
            if t.last != Some(target) {
                t.pending = Some(target);
                self.driver.set_speed(i, Some(target))?;
                if self.driver.state(i)? != (false, target) {
                    return Err(changed());
                }
                t.last = t.pending.take();
            }
        }
        Ok(())
    }
    pub(super) fn restore(&mut self) -> Result<()> {
        let mut failure = None;
        for (i, t) in self.targets.iter_mut().enumerate() {
            if t.last.is_none() && t.pending.is_none() {
                continue;
            }
            let i = i as u32;
            let res = (|| {
                let (auto, v) = self.driver.state(i)?;
                if !auto {
                    if ![t.last, t.pending].contains(&Some(v)) {
                        return Err(changed());
                    }
                    self.driver.set_speed(i, None)?;
                    if !self.driver.state(i)?.0 {
                        return Err(changed());
                    }
                }
                *t = Target::default();
                Ok(())
            })();
            if let Err(e) = res {
                failure = Some(e)
            }
        }
        failure.map_or(Ok(()), Err)
    }
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
pub(super) fn fans(w: &Worker, f: &dyn Fans, temperature: impl Fn() -> Result<u32>) -> Result<()> {
    let mut guard = Guard::new(f)?;
    let result = (|| {
        let initial = temperature()?;
        thermal(initial)?;
        if initial >= 72 {
            return Err(Error::other("GPU ≥ 72 °C"));
        }
        while !w.stopped(0) {
            if crate::cache::processes()?.contains("msiafterburner") {
                return Err(changed());
            }
            guard.update(temperature()?)?;
            w.active()?;
            if w.stopped(500) {
                break;
            }
        }
        Ok(())
    })();
    if guard.restore().is_err() {
        std::thread::sleep(Duration::from_millis(250));
        guard.restore().map_err(|_| {
            Error::other("Confira a ventoinha no driver. Modo automático não confirmado.")
        })?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Fake(RefCell<[(bool, u32); 2]>, bool);
    impl Fans for Fake {
        fn count(&self) -> Result<u32> {
            Ok(2)
        }
        fn state(&self, i: u32) -> Result<(bool, u32)> {
            Ok(self.0.borrow()[i as usize])
        }
        fn set_speed(&self, i: u32, n: Option<u32>) -> Result<()> {
            self.0.borrow_mut()[i as usize] = (n.is_none(), n.unwrap_or(30));
            if self.1 && i == 1 && n.is_some() {
                return Err(changed());
            }
            Ok(())
        }
    }
    #[test]
    fn partial_fan_failure_restores_all() {
        let f = Fake(RefCell::new([(true, 30); 2]), true);
        let mut g = Guard {
            driver: &f,
            targets: vec![Target::default(); 2],
        };
        assert!(g.update(61).is_err());
        drop(g);
        assert_eq!(fan_cap(&f).unwrap(), 2);
    }
    #[test]
    fn never_slow_or_overwrite_another_controller() {
        let f = Fake(RefCell::new([(true, 95); 2]), false);
        let mut g = Guard {
            driver: &f,
            targets: vec![Target::default(); 2],
        };
        g.update(50).unwrap();
        assert_eq!(f.state(0).unwrap(), (false, 95));
        g.update(71).unwrap();
        g.update(50).unwrap();
        assert_eq!(f.state(0).unwrap(), (false, 100));
        assert!(g.update(78).is_err());
        f.0.borrow_mut()[0] = (false, 90);
        assert!(g.restore().is_err());
        assert_eq!(f.state(0).unwrap(), (false, 90));
        assert!(f.state(1).unwrap().0);
        assert!(fan_cap(&f).is_err());
    }
}
