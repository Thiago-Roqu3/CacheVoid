use super::*;
#[test]
fn latency_only_never_adds_boost_or_overrides_conflicts() {
    for integrated in [false, true] {
        let mut v = view(integrated);
        let choices = v.low_latency().unwrap();
        assert_eq!(choices.iter().flatten().count(), 1);
        assert_eq!(choices[5], Some(Setting::on(1)));
        v.rows[5].as_mut().unwrap().cap.conflicts = 1 << 5;
        assert!(v.low_latency().is_none());
        v.rows[5] = None;
        assert!(v.low_latency().is_none());
    }
}
#[test]
fn integrated_profile_filters_and_latency_are_capability_checked() -> Result<()> {
    assert!(view(false).automatic(Mode::Auto, true).is_err());
    let mut v = view(true);
    let choices = |v: &View, m, ac| -> Result<Option<Choices>> {
        let Some(admin::Task::Intel3d(r)) = v.automatic(m, ac)?.request else {
            panic!()
        };
        Ok(r.choices)
    };
    let initial = choices(&v, Mode::Performance, true)?.unwrap();
    assert_eq!(initial[0], Some(Setting::on(0)));
    assert_eq!(initial[5], Some(Setting::on(1)));
    assert!(initial[6].is_none() && initial[7].is_none());
    assert_eq!(choices(&v, Mode::Performance, false)?.unwrap()[5], None);
    v.rows[5].as_mut().unwrap().cap.conflicts = 1 << 5;
    assert_eq!(choices(&v, Mode::Performance, true)?.unwrap()[5], None);
    v.backup = Some(v.plan(choices(&v, Mode::Auto, true)?)?);
    assert!(choices(&v, Mode::Balanced, false)?.is_none());
    Ok(())
}
use std::{cell::RefCell, collections::BTreeMap};

pub(super) fn view(integrated: bool) -> View {
    View {
        rebar: None,
        adapter: Adapter {
            name: if integrated {
                "Intel integrated"
            } else {
                "Intel discrete"
            }
            .into(),
            version: 101,
            device: 1234,
            subsystem: 456,
            address: if integrated { 512 } else { 65536 },
            integrated,
        },
        rows: IDS.map(|id| {
            Some(Row {
                current: match id {
                    FPS => Setting {
                        number: 75,
                        enabled: 0,
                    },
                    6 | 7 => Setting::on(75),
                    5 => Setting::on(1),
                    _ => Setting::on(0),
                },
                cap: Cap {
                    options: u64::MAX,
                    conflicts: 0,
                    low: 30,
                    high: 360,
                    step: 1,
                    initial: 60,
                },
            })
        }),
        backup: None,
    }
}
fn all() -> Choices {
    [0, 16, 1, 4, 3, 1, 144, 60, 60].map(|n| Some(Setting::on(n)))
}
struct Temp(String);
impl Drop for Temp {
    fn drop(&mut self) {
        assert_eq!(
            unsafe {
                RegDeleteTreeW(
                    HKEY_CURRENT_USER,
                    super::super::registry::wide(&self.0).as_ptr(),
                )
            },
            0
        );
    }
}
fn sandbox() -> Result<(Temp, Key)> {
    let name = format!(
        r"Software\TRTweaks-Intel-Test-{:016x}",
        getrandom::u64().unwrap()
    );
    let key = Key::create(HKEY_CURRENT_USER, &name, REG_OPTION_VOLATILE)?;
    Ok((Temp(name), key))
}
struct Device {
    values: BTreeMap<u32, Setting>,
    writes: usize,
    fail_at: Option<usize>,
    ignore_at: Option<usize>,
}
struct Fake<'a>(&'a RefCell<Device>);
impl Driver<Setting> for Fake<'_> {
    fn read(&self, id: u32) -> Result<Setting> {
        self.0
            .borrow()
            .values
            .get(&id)
            .copied()
            .ok_or_else(conflict)
    }
    fn write(&mut self, id: u32, value: Setting) -> Result<()> {
        let mut d = self.0.borrow_mut();
        d.writes += 1;
        if d.ignore_at != Some(d.writes) {
            d.values.insert(id, value);
        }
        if d.fail_at == Some(d.writes) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
}
fn fixture(integrated: bool) -> (Backup, RefCell<Device>) {
    let b = view(integrated).plan(Some(all())).unwrap();
    let values = b.changes.iter().map(|c| (c.id, c.before)).collect();
    (
        b,
        RefCell::new(Device {
            values,
            writes: 0,
            fail_at: None,
            ignore_at: None,
        }),
    )
}

#[test]
fn global_backups_isolate_integrated_discrete_and_driver_versions() -> Result<()> {
    let (_temp, key) = sandbox()?;
    let (b, a) = fixture(true);
    let (other, d) = fixture(false);
    transact(&key, &b, false, || Ok(Fake(&a)))?;
    transact(&key, &other, false, || Ok(Fake(&d)))?;
    assert_eq!(a.borrow().writes, COUNT);
    let raw = key.get(&b.adapter.key())?.unwrap();
    let saved = Backup::decode(&raw, &b.adapter)?;
    assert_eq!(saved, b);
    let mut updated = b.adapter.clone();
    updated.version += 1;
    assert!(key.get(&updated.key())?.is_none());
    assert!(Backup::decode(&raw, &updated).is_err());
    assert!(Backup::decode(&raw, &other.adapter).is_err());
    assert!(transact(&key, &b, false, || Ok(Fake(&a))).is_err());
    transact(&key, &saved, true, || Ok(Fake(&a)))?;
    verify(&Fake(&a), &b.changes, true)?;
    assert!(key.get(&b.adapter.key())?.is_none());
    verify(&Fake(&d), &other.changes, false)?;
    transact(&key, &other, true, || Ok(Fake(&d)))?;
    verify(&Fake(&d), &other.changes, true)
}
#[test]
fn failed_or_ignored_writes_undo_only_touched_settings() -> Result<()> {
    let (_temp, key) = sandbox()?;
    for n in 1..=COUNT {
        for fail in [true, false] {
            let (b, d) = fixture(true);
            if fail {
                d.borrow_mut().fail_at = Some(n);
            } else {
                d.borrow_mut().ignore_at = Some(n);
            }
            assert!(transact(&key, &b, false, || Ok(Fake(&d))).is_err());
            verify(&Fake(&d), &b.changes, true)?;
            assert_eq!(d.borrow().writes, 2 * n - usize::from(!fail));
            assert!(key.get(&b.adapter.key())?.is_none());
        }
    }
    Ok(())
}
#[test]
fn interrupted_restore_can_resume_and_external_changes_are_preserved() -> Result<()> {
    let (_temp, key) = sandbox()?;
    let (b, d) = fixture(false);
    transact(&key, &b, false, || Ok(Fake(&d)))?;
    d.borrow_mut().values.insert(5, Setting::on(2));
    assert!(transact(&key, &b, true, || Ok(Fake(&d))).is_err());
    assert_eq!(d.borrow().writes, COUNT);
    assert_eq!(Fake(&d).read(5)?, Setting::on(2));
    d.borrow_mut().values.insert(5, Setting::on(0));
    d.borrow_mut().fail_at = Some(COUNT + 2);
    assert!(transact(&key, &b, true, || Ok(Fake(&d))).is_err());
    assert_eq!(key.get(&b.adapter.key())?, Some(b.encode()?));
    transact(&key, &b, true, || Ok(Fake(&d)))?;
    verify(&Fake(&d), &b.changes, true)
}
#[test]
fn invalid_backup_and_unlisted_values_block_restore() -> Result<()> {
    let mut v = view(true);
    let b = v.plan(Some(all()))?;
    for i in 0..4 {
        let mut bad = b.clone();
        match i {
            0 => bad.changes.clear(),
            1 => bad.changes[1].id = 5,
            2 => bad.changes[2].id = 52,
            _ => bad.adapter.version += 1,
        }
        assert!(Backup::decode(&bad.encode()?, &v.adapter).is_err());
    }
    let mut raw = b.encode()?;
    raw.data.truncate(6);
    assert!(Backup::decode(&raw, &v.adapter).is_err());
    v.backup = Some(b);
    assert!(v.plan(None).is_ok());
    assert!(v.plan(Some(all())).is_err());
    v.backup.as_mut().unwrap().changes[0].before = Setting::on(i32::MAX);
    assert!(v.plan(None).is_err());
    Ok(())
}
#[test]
fn options_obey_driver_masks_range_step_and_conflicts() {
    let mut v = view(false);
    assert!(v.plan(Some([None; COUNT])).is_err());
    let mut choices = all();
    v.rows[2].as_mut().unwrap().cap.conflicts = 1 << 8;
    assert!(v.plan(Some(choices)).is_err());
    choices[3] = None;
    assert!(v.plan(Some(choices)).is_ok());
    v.rows[2].as_mut().unwrap().cap.conflicts = 1 << 17;
    assert!(v.plan(Some(choices)).is_err());
    choices[2] = None;
    v.rows[0].as_mut().unwrap().cap.options = 2;
    assert!(v.plan(Some(choices)).is_err());
    choices[0] = None;
    v.rows[6].as_mut().unwrap().cap.step = 5;
    assert!(v.plan(Some(choices)).is_err());
    choices[6] = Some(Setting::on(120));
    assert!(v.plan(Some(choices)).is_ok());
    choices[6] = Some(Setting::on(480));
    assert!(v.plan(Some(choices)).is_err());
    v.rows[6] = None;
    assert!(v.plan(Some(choices)).is_err());
}
#[test]
fn frame_limit_can_be_disabled_without_losing_the_custom_limit() -> Result<()> {
    let mut v = view(true);
    let current = Setting::on(133);
    v.rows[6].as_mut().unwrap().current = current;
    let mut choices = [None; COUNT];
    choices[6] = Some(Setting {
        number: 133,
        enabled: 0,
    });
    let b = v.plan(Some(choices))?;
    assert_eq!(b.changes[0].before, current);
    assert_eq!(b.changes.len(), 1);
    choices[6] = Some(Setting {
        number: 120,
        enabled: 0,
    });
    assert!(v.plan(Some(choices)).is_err());
    Ok(())
}

#[test]
#[ignore = "Read-only Intel IGCL discovery on this PC"]
fn local_intel3d_discovery() -> Result<()> {
    let views = panel::scan()?;
    println!("Intel GPUs with readable IGCL 3D settings: {}", views.len());
    for v in views {
        println!(
            "{} • {}",
            v.adapter.label(),
            v.rows.iter().flatten().count()
        );
        assert!(!v.adapter.name.is_empty());
        assert!(v.plan(Some([None; COUNT])).is_err());
    }
    Ok(())
}

#[test]
fn lost_backup_on_reopen_causes_rollback_and_replacement_is_preserved() -> Result<()> {
    for replace in [true, false] {
        let (_temp, key) = sandbox()?;
        let (b, d) = fixture(false);
        let name = b.adapter.key();
        let mut other = b.clone();
        other.changes.pop();
        let replacement = replace.then_some(other.encode()?);
        let mut calls = 0;
        let result = transact(&key, &b, false, || {
            calls += 1;
            if calls == 2 {
                key.replace(&name, Some(&b.encode()?), replacement.as_ref())?;
            }
            Ok(Fake(&d))
        });
        assert!(result.is_err());
        assert_eq!(key.get(&name)?, replacement);
        verify(&Fake(&d), &b.changes, !replace)?;
    }
    Ok(())
}

#[test]
fn stale_selection_does_not_create_backup_or_write() -> Result<()> {
    let (_temp, key) = sandbox()?;
    let (b, d) = fixture(true);
    d.borrow_mut().values.insert(FPS, Setting::on(90));
    assert!(transact(&key, &b, false, || Ok(Fake(&d))).is_err());
    assert_eq!(d.borrow().writes, 0);
    assert!(key.get(&b.adapter.key())?.is_none());
    Ok(())
}

#[test]
fn presets_skip_conflicts_and_noops_on_both_adapter_types() {
    use super::super::presets::Preset::*;
    for integrated in [true, false] {
        let mut v = view(integrated);
        for (p, n) in [(Performance, 0), (Balanced, 1), (Quality, 2)] {
            let choices = v.preset(p);
            assert_eq!(choices[0], (n != 1).then_some(Setting::on(n)));
            assert!(
                v.plan(Some(choices))
                    .unwrap()
                    .changes
                    .iter()
                    .all(|c| matches!(c.id, 0 | 3 | 5))
            );
        }
        v.rows[1].as_mut().unwrap().cap.conflicts = 1 << 17;
        assert_eq!(v.preset(Quality)[1], None);
        assert_eq!(v.preset(Clear), [None; COUNT]);
    }
}

#[test]
fn adaptive_and_sharpening_keep_levels_and_respect_step() {
    let mut v = view(true);
    let mut row = v.rows[7].unwrap();
    assert_eq!(
        row.cap.choices(6, row.current),
        vec![
            Setting {
                number: 75,
                enabled: 0
            },
            Setting::on(60)
        ]
    );
    row.cap.initial = 61;
    row.cap.step = 5;
    assert_eq!(row.cap.choices(6, row.current).len(), 1);
    v.rows[7] = Some(row);
    let mut choices = [None; COUNT];
    choices[7] = Some(Setting::on(61));
    assert!(v.plan(Some(choices)).is_err());
    choices[7] = Some(Setting {
        number: 75,
        enabled: 0,
    });
    assert!(v.plan(Some(choices)).is_ok());
}
#[test]
fn integrated_recommendations_skip_conflicts_and_leave_fps_untouched() {
    let mut v = view(true);
    v.rows[3].as_mut().unwrap().current = Setting::on(4);
    v.rows[0].as_mut().unwrap().cap.conflicts = 1 << 17;
    let c = v.reduced_load();
    assert!(c[0].is_none() && c[6].is_none() && c[7].is_none());
    assert_eq!(c[3], Some(Setting::on(0)));
    assert_eq!(
        c[8],
        Some(Setting {
            number: 75,
            enabled: 0
        })
    );
    assert!(v.plan(Some(c)).is_ok());
}
