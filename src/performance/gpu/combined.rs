//! Four controls on one adapter, one worker and one rollback path.
use super::*;

pub(in crate::performance::gpu) struct Setup<'a> {
    pub card: &'a dyn Adapter,
    pub core: &'a dyn Control,
    pub memory: &'a dyn Control,
    pub fans: &'a dyn Fans,
}
impl Setup<'_> {
    pub(in crate::performance::gpu) fn plan(&self) -> Result<Vec<u32>> {
        check_scan_temperature(self.card)?;
        let mut levels = limits(self.card)?;
        let max = limit(self.core.read()?)?.min(limit(self.memory.read()?)?);
        fan_cap(self.fans)?;
        levels.truncate(1 + (max / STEP) as usize);
        Ok(levels)
    }

    pub(in crate::performance::gpu) fn run(&self, w: &Worker) -> Result<()> {
        let plan = self.plan()?;
        let board = self.card.board();
        let end = w.verify_replay(board, Mode::Combined, self.card.memory_bytes(), &plan)?;
        let intel = board.uuid.starts_with("IGCL-");
        let amd = board.uuid.starts_with("ADLX-");
        let cap = end as i32 * STEP;
        let memory_label = if amd {
            format!("VRAM +{cap} MHz")
        } else {
            setting(Mode::Memory, cap, intel, self.card.memory_bytes())
        };
        let power = if amd {
            format!("{}%", plan[end])
        } else {
            format!("{:.1} W", plan[end] as f64 / 1000.)
        };
        let fan = if amd {
            "mínimo elevado na curva AMD"
        } else {
            "75 a 100%"
        };
        let waiver = if intel {
            "\nA confirmação aceita os riscos do ajuste Intel. Se o driver adiar a VRAM, o teste será interrompido. Confira o perfil antes de reiniciar."
        } else {
            ""
        };
        admin::confirm(&format!(
            "{}{} • Automático combinado\nAté +{} MHz no núcleo e {memory_label}. Limite de potência até {power}. Ventoinhas • {fan}.\nTeste Direct3D com risco de travamento, perda de dados, danos e perda de garantia. Salve o trabalho e feche outros controladores. A restauração pode falhar em caso de travamento.{waiver}",
            w.replay_notice(),
            board.label(),
            cap
        ))?;
        self.execute(w, plan)
    }

    fn execute(&self, w: &Worker, levels: Vec<u32>) -> Result<()> {
        if w.stopped(0) {
            return Ok(());
        }
        if self.plan()? != levels {
            return Err(changed());
        }
        w.verify_replay(
            self.card.board(),
            Mode::Combined,
            self.card.memory_bytes(),
            &levels,
        )?;
        self.card.authorize()?;
        let mut power = Guard {
            gpu: self.card,
            current: levels[0],
            levels,
            pending: None,
        };
        let mut boost = Boost::new(self)?;
        let outcome = scan(w, self.card, &mut power, Some(&mut boost));
        for attempt in 0..3 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(300));
            }
            if boost.restore(&mut power).is_ok() {
                return outcome;
            }
        }
        Err(Error::other(
            "Restauração incompleta. Confira núcleo, VRAM, limite de potência e ventoinhas no driver.",
        ))
    }
}

pub(super) struct Boost<'a> {
    core: Session<'a>,
    memory: Session<'a>,
    fans: cooling::Guard<'a>,
    cooling: bool,
}
impl<'a> Boost<'a> {
    fn new(setup: &Setup<'a>) -> Result<Self> {
        Ok(Self {
            core: Session {
                gpu: setup.core,
                current: 0,
                previous: 0,
            },
            memory: Session {
                gpu: setup.memory,
                current: 0,
                previous: 0,
            },
            fans: cooling::Guard::new(setup.fans)?,
            cooling: false,
        })
    }
    pub(super) fn check(&mut self, temp: u32) -> Result<()> {
        self.core.verify()?;
        self.memory.verify()?;
        if self.cooling {
            self.fans.update(temp)?;
        }
        Ok(())
    }
    pub(super) fn apply(
        &mut self,
        w: &Worker,
        card: &dyn Adapter,
        power: &mut Guard<'_>,
        index: usize,
    ) -> Result<()> {
        let stage = STEP * index as i32;
        self.cooling = true;
        self.check(check_scan_temperature(card)?)?;
        if w.stopped(0) {
            return Ok(());
        }
        // Reduce the limit before raising clocks. When revisiting a lower
        // stage, lower both clocks before relaxing the cap.
        let rising = stage > self.core.current;
        if rising {
            power.apply(index)?;
        }
        for memory in [false, true] {
            power.verify()?;
            self.check(check_scan_temperature(card)?)?;
            if w.stopped(0) {
                return Ok(());
            }
            if memory {
                self.memory.move_to(stage)?;
            } else {
                self.core.move_to(stage)?;
            }
        }
        self.check(check_scan_temperature(card)?)?;
        if !rising && !w.stopped(0) {
            power.apply(index)?;
        }
        power.verify()?;
        #[cfg(test)]
        println!(
            "Verified stage {index}, core={} memory stage={} cap={}",
            self.core.current, self.memory.current, power.current
        );
        Ok(())
    }
    fn restore(&mut self, power: &mut Guard<'_>) -> Result<()> {
        // Evaluate every rollback even if a different control failed.
        let memory = self.memory.restore();
        let core = self.core.restore();
        let cap = power.restore();
        let fans = self.fans.restore();
        memory.and(core).and(cap).and(fans)?;
        self.core.verify()?;
        self.memory.verify()?;
        power.verify()
    }
}

#[cfg(test)]
#[test]
#[ignore = "Writes real GPU settings. Requires explicit GPU UUID and an elevated test process."]
fn hardware_combined_session() -> Result<()> {
    hardware_session(false)
}

#[cfg(test)]
#[test]
#[ignore = "Verifies a previously confirmed profile. Requires explicit device UUID and stage."]
fn hardware_saved_session() -> Result<()> {
    hardware_session(true)
}

#[cfg(test)]
fn hardware_session(saved: bool) -> Result<()> {
    use std::thread;
    let uuid = std::env::var("TR_TEST_COMBINED_GPU").map_err(Error::other)?;
    if !admin::elevated() || !uuid.starts_with("GPU-") {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let _lock = tuning_lock()?;
    let driver = Driver::open()?;
    let card = driver
        .cards()?
        .into_iter()
        .find(|c| c.board.uuid == uuid)
        .ok_or(io::ErrorKind::NotFound)?;
    let key = getrandom::u64().map_err(|_| Error::other("RNG"))?;
    let signals = Signals::connect(key, true)?;
    let _adapter = adapter_lock(&card.board.uuid)?;
    let mut worker = Worker {
        parent: owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, std::process::id()) })?,
        signals: Signals::connect(key, false)?,
        replay: None,
        scan_lock: Default::default(),
    };
    let setup = Setup {
        card: &card,
        core: &Nvidia(&card, false),
        memory: &Nvidia(&card, true),
        fans: &card,
    };
    let plan = setup.plan()?;
    let mut last = plan.len() - 1;
    if saved {
        let device = Device::read(&card.board)?;
        last = std::env::var("TR_TEST_CONFIRMED_STAGE")
            .map_err(Error::other)?
            .parse::<usize>()
            .map_err(Error::other)?;
        let target = profiles::roundtrip(device, &plan, last)?;
        worker.replay = Some(target.clone());
        assert!(worker.matches(&card.board.uuid, &target.device.key, || {
            Device::read(&card.board).ok()
        }));
        println!("{}", worker.replay_notice());
    }
    println!(
        "{} initial plan {plan:?} core={} memory={} fan={:?} temp={}",
        card.board.label(),
        card.clock()?.value,
        card.offset(true)?.value,
        card.state(0)?,
        card.temperature()?
    );
    let result = thread::scope(|s| {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let ui = &signals;
        s.spawn(move || {
            let start = Instant::now();
            while rx.recv_timeout(Duration::from_millis(200))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                if ui.sent(ACTIVE) {
                    thread::sleep(Duration::from_secs(3));
                    let _ = ui.send(STOP);
                    break;
                }
                if start.elapsed() > Duration::from_secs(165) {
                    let _ = ui.send(STOP);
                    break;
                }
            }
        });
        let result = setup.execute(&worker, plan.clone());
        drop(tx);
        result
    });
    println!(
        "active={} final core={} memory={} fan={:?} cap={} enforced={} temp={}",
        signals.sent(ACTIVE),
        card.clock()?.value,
        card.offset(true)?.value,
        card.state(0)?,
        card.requested()?,
        card.enforced()?,
        card.temperature()?
    );
    assert_eq!(setup.plan()?, plan);
    result?;
    assert!(signals.sent(BASE + last));
    if saved {
        assert!(signals.sent(ACTIVE), "saved stage did not qualify twice");
        assert!(signals.sent(CHOSEN + last));
        let target = worker.replay.as_ref().unwrap();
        profiles::print_verified_profile(&card.board, target)?;
    }
    assert!(!signals.sent(STOP) || signals.sent(ACTIVE));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Offset(Cell<i32>, i32);
    impl Control for Offset {
        fn read(&self) -> Result<Clock> {
            let mut c = Clock::default();
            c.value = self.0.get();
            c.max = self.1;
            Ok(c)
        }
        fn set(&self, n: i32) -> Result<()> {
            self.0.set(n);
            Ok(())
        }
    }
    struct Fake {
        cap: Cell<u32>,
        temp: Cell<u32>,
        fan: Cell<Option<u32>>,
        lag: Cell<bool>,
    }
    impl Power for Fake {
        fn requested(&self) -> Result<u32> {
            Ok(self.cap.get())
        }
        fn enforced(&self) -> Result<u32> {
            if self.cap.get() != 100 && self.lag.replace(false) {
                return Ok(100);
            }
            self.requested()
        }
        fn write(&self, n: u32) -> Result<()> {
            self.cap.set(n);
            Ok(())
        }
    }
    impl Adapter for Fake {
        fn board(&self) -> &Board {
            unreachable!()
        }
        fn levels(&self) -> Result<Vec<u32>> {
            Ok(vec![100, 95, 90, 85, 80])
        }
        fn profile(&self) -> Result<()> {
            Ok(())
        }
        fn temperature(&self) -> Result<u32> {
            Ok(self.temp.get())
        }
        fn sample(&self, _: &mut Window) -> Result<(f64, bool)> {
            unreachable!()
        }
    }
    impl Fans for Fake {
        fn count(&self) -> Result<u32> {
            Ok(1)
        }
        fn state(&self, _: u32) -> Result<(bool, u32)> {
            Ok((self.fan.get().is_none(), self.fan.get().unwrap_or(30)))
        }
        fn set_speed(&self, _: u32, n: Option<u32>) -> Result<()> {
            self.fan.set(n);
            Ok(())
        }
    }
    fn factory() -> Fake {
        Fake {
            cap: Cell::new(100),
            temp: Cell::new(50),
            fan: Cell::new(None),
            lag: Cell::new(true),
        }
    }
    #[test]
    fn combined_gates_all_four_controls_and_temperature() {
        let gpu = factory();
        let core = Offset(Cell::new(0), 60);
        let memory = Offset(Cell::new(0), 30);
        let setup = Setup {
            card: &gpu,
            core: &core,
            memory: &memory,
            fans: &gpu,
        };
        // Check the independent guards without relying on local driver availability.
        assert_eq!(limit(memory.read().unwrap()).unwrap(), 30);
        gpu.temp.set(72);
        assert!(setup.plan().is_err());
        gpu.temp.set(71);
        assert!(check_scan_temperature(&gpu).is_ok());
        gpu.fan.set(Some(75));
        assert!(Boost::new(&setup).is_err());
        gpu.fan.set(None);
        let mut b = Boost::new(&setup).unwrap();
        assert!(b.core.move_to(30).is_err());
        b.core.advance().unwrap();
        b.memory.advance().unwrap();
        b.memory.advance().unwrap();
        assert!(b.memory.advance().is_err());
        b.memory.move_to(15).unwrap();
        assert!(monitor(&gpu, Some(&mut b), true).is_ok());
        gpu.temp.set(78);
        assert!(monitor(&gpu, Some(&mut b), false).is_err());
        drop(b);
        assert_eq!((core.0.get(), memory.0.get()), (0, 0));
    }
    #[test]
    fn combined_preserves_foreign_clock_while_restoring_other_controls() {
        let gpu = factory();
        let core = Offset(Cell::new(0), 60);
        let memory = Offset(Cell::new(0), 60);
        let setup = Setup {
            card: &gpu,
            core: &core,
            memory: &memory,
            fans: &gpu,
        };
        let mut power = Guard {
            gpu: &gpu,
            levels: gpu.levels().unwrap(),
            current: 100,
            pending: None,
        };
        let mut b = Boost::new(&setup).unwrap();
        b.cooling = true;
        b.check(62).unwrap();
        power.apply(1).unwrap();
        assert!(!gpu.lag.get());
        b.core.advance().unwrap();
        b.memory.advance().unwrap();
        assert_eq!(gpu.fan.get(), Some(85));
        memory.0.set(45);
        assert!(b.check(55).is_err());
        assert!(b.restore(&mut power).is_err());
        drop(b);
        assert_eq!(
            (core.0.get(), memory.0.get(), gpu.fan.get(), gpu.cap.get()),
            (0, 45, None, 100)
        );
    }
}
