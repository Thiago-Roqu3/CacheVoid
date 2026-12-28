use super::*;
use std::cell::Cell;
fn desktop() -> Hardware {
    Hardware {
        cpu: "Ryzen 7 5700".into(),
        cores: 8,
        caches: 1,
        build: 26200,
        ram: 16 * GIB,
        medium: "SSD".into(),
        healthy: true,
        free: 40 * GIB,
        sysmain: true,
        adapters: vec![("RTX".into(), 0x10de, false)],
        parking: Some(100),
        ..Default::default()
    }
}
fn pending() -> Review {
    Review::new("0".into(), "1".into(), false)
}
fn applied() -> Review {
    Review::new("1".into(), "0".into(), true)
}
#[test]
fn stopped_sysmain_blocks_related_changes_even_after_review() {
    let mut h = desktop();
    h.medium = "HDD".into();
    let p = Plan::build(desktop(), |_| Ok(pending()));
    h.sysmain = false;
    assert!(!h.candidates().iter().any(|i| matches!(i, Admin(_))));
    assert!(
        run_batch(
            &p.picks,
            &h,
            |_| Ok(pending()),
            |_| panic!(),
            &AtomicUsize::new(0)
        )
        .is_err()
    );
}
#[test]
fn amd_intel_uma_and_disk_rules() {
    let mut h = desktop();
    assert_eq!(
        h.candidates(),
        [
            User("AutoGameModeEnabled"),
            User("AllowAutoGameMode"),
            WINDOWED,
            Admin(Compression)
        ]
    );
    h.cpu = "AMD Ryzen 9 7950X3D".into();
    assert!(!h.candidates().contains(&Balanced));
    h.caches = 2;
    assert!(h.candidates().contains(&Balanced));
    h.cpu = "Intel Core".into();
    h.hybrid = true;
    h.ram = 24 * GIB;
    assert!(!h.candidates().contains(&Admin(Compression)));
    for vendor in [0x8086, 0x1002] {
        h.adapters = vec![("UMA".into(), vendor, true)];
        assert!(h.candidates().contains(&Admin(Compression)));
        assert!(h.candidates().contains(&WINDOWED));
        assert!(h.candidates().contains(&Balanced));
    }
    h.medium = "HDD".into();
    h.parking = Some(10);
    assert!(!h.candidates().contains(&Balanced));
    assert!(h.candidates().contains(&Admin(Prefetch)));
    h.healthy = false;
    assert!(!h.candidates().contains(&Admin(Prefetch)));
    h.healthy = true;
    h.sysmain = false;
    assert!(!h.candidates().contains(&Admin(Prefetch)));
    h.sysmain = true;
    h.free = 5 * GIB;
    h.ram = 8 * GIB;
    h.build = 19045;
    assert_eq!(h.candidates().len(), 2);
    assert!(Hardware::default().candidates().is_empty());
}
#[test]
fn excludes_owned_active_and_unreadable_and_updates_estimate() {
    let mut plan = Plan::build(desktop(), |item| match item {
        WINDOWED => Ok(Review::new("1".into(), "1".into(), false)),
        User("AutoGameModeEnabled") => Ok(applied()),
        Admin(_) => Err(io::ErrorKind::PermissionDenied.into()),
        _ => Ok(pending()),
    });
    assert_eq!(plan.notes.len(), 3);
    assert_eq!(plan.selected().len(), 1);
    assert_eq!(estimate(&plan.picks), (1, 3, 10));
    plan.picks[0].selected = false;
    assert_eq!(estimate(&plan.picks), (0, 0, 0));
}
#[test]
fn rejects_stale_duplicate_or_restore_before_any_write() {
    let plan = Plan::build(desktop(), |_| Ok(pending()));
    let mut picks = plan.selected();
    let done = AtomicUsize::new(0);
    let test = |items: &[Pick]| {
        run_batch(
            items,
            &plan.hardware,
            |_| Ok(pending()),
            |_| panic!(),
            &done,
        )
    };
    assert!(test(&[]).is_err());
    picks[2].view = applied();
    assert!(test(&picks).is_err());
    picks[2].view = pending();
    picks[2].item = picks[0].item;
    assert!(test(&picks).is_err());
    picks[2].item = Admin(Cache);
    assert!(test(&picks).is_err());
    picks[2].item = WINDOWED;
    picks[2].view.before = "—".into();
    assert!(test(&picks).is_err());
}
#[test]
fn stops_on_failed_verification_and_only_counts_confirmed_writes() {
    let plan = Plan::build(desktop(), |_| Ok(pending()));
    let done = AtomicUsize::new(0);
    for failure in [Some(1), None] {
        let writes = Cell::new(0);
        done.store(0, Ordering::Relaxed);
        let r = run_batch(
            &plan.picks,
            &plan.hardware,
            |item| {
                let index = plan.picks.iter().position(|p| p.item == item).unwrap();
                Ok(if index < writes.get() && Some(index) != failure {
                    applied()
                } else {
                    pending()
                })
            },
            |_| {
                writes.set(writes.get() + 1);
                Ok(())
            },
            &done,
        );
        assert_eq!(r.is_err(), failure.is_some());
        assert_eq!(writes.get(), if failure.is_some() { 2 } else { 4 });
        assert_eq!(done.load(Ordering::Relaxed), failure.unwrap_or(4));
    }
}
#[test]
fn review_ui_and_failed_job_never_restart() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut w = Wizard::Ready(Plan::build(desktop(), |_| Ok(pending())));
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(680., 410.),
        )),
        ..Default::default()
    };
    let out = crate::ui::test_frame(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| assert!(!w.show(ui)));
    });
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().contains("Ryzen")))
    );
    w = Wizard::Applying {
        started: Instant::now(),
        items: vec![],
        done: Arc::new(AtomicUsize::new(0)),
        job: std::thread::spawn(|| Err(io::ErrorKind::PermissionDenied.into())),
    };
    while matches!(w, Wizard::Applying { .. }) {
        std::thread::yield_now();
        w.poll();
    }
    assert!(matches!(w, Wizard::Result { success: false, .. }));
}
#[test]
#[ignore = "Local read-only recommendation review"]
fn local_recommendations() {
    // Tests normally use a disposable profile. Import just these snapshots
    // to exercise the same backup validation as the local UI, without writes
    // to the user's profile or registry.
    let profile =
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join(crate::APP_NAME);
    for name in [
        "AutoGameModeEnabled",
        "AllowAutoGameMode",
        "DirectXUserGlobalSettings",
    ] {
        let key = if name == "DirectXUserGlobalSettings" {
            r"Software\Microsoft\DirectX\UserGpuPreferences"
        } else {
            r"Software\Microsoft\GameBar"
        };
        let id = crate::sha256_hex(format!("{key}\\{name}").to_lowercase().as_bytes());
        let file = format!("pref-{id}.json");
        let src = profile.join(&file);
        if src.is_file() {
            assert!(src.metadata().unwrap().len() <= 32768);
            std::fs::copy(src, crate::library::data(&file).unwrap()).unwrap();
            let state = User(name).inspect().unwrap();
            assert!(state.undo);
            println!("{name} {state:?}");
        }
    }
    let plan = Plan::scan().unwrap();
    println!("{}\n{:?}", plan.hardware.summary(), plan.notes);
    for p in plan.selected() {
        println!("{} {:?}", p.item.key(), p.view);
    }
    println!("count + seconds {:?}", estimate(&plan.picks));
    assert!(plan.hardware.ram > 0 && plan.hardware.cores > 0);
}

#[test]
fn manual_power_options_and_multiple_gpus_are_advice_only() {
    let mut hw = desktop();
    hw.maximum_ac = Some(70);
    hw.boost_ac = Some(0);
    hw.adapters.push(("Intel".into(), 0x8086, true));
    let plan = Plan::build(hw, |_| Ok(pending()));
    assert_eq!(plan.notes.len(), 3);
    assert!(plan.notes.iter().any(|n| n.contains("70%")));
    assert!(!plan.picks.iter().any(|p| matches!(p.item, Ac(_))));
    let manual = Pick {
        item: Ac(AcSetting::Maximum),
        selected: true,
        view: pending(),
    };
    assert!(
        run_batch(
            &[manual],
            &plan.hardware,
            |_| Ok(pending()),
            |_| panic!("unexpected write"),
            &AtomicUsize::new(0)
        )
        .is_err()
    );
}
