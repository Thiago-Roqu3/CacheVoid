use super::*;
#[test]
#[ignore = "Read-only profile discovery. Requires NVIDIA NVAPI."]
fn local_nv_profiles() -> Result<()> {
    for (i, name) in PROFILES.iter().enumerate() {
        let d = match Session::open(i as u8) {
            Ok(d) => d,
            Err(e) if i != 0 => {
                println!("{name}: {e}");
                continue;
            }
            Err(e) => return Err(e),
        };
        let v = View::inspect(i as u8, &d)?;
        let supported = v.rows.iter().flatten().count();
        if i == 0 {
            let cache = v.rows[9].as_ref();
            println!(
                "Shader cache {:?}, choices {:?}",
                cache.map(|r| r.current),
                cache.map(|r| &r.options)
            );
        }
        println!("{} {name} {supported}/{COUNT}", v.gpu);
        assert!(supported > 0);
    }
    Ok(())
}

#[test]
#[ignore = "NVIDIA DRS in-memory staging only, never calls SaveSettings"]
fn local_nv_staging() -> Result<()> {
    let mut count = 0;
    for index in 0..PROFILES.len() as u8 {
        let Ok(mut d) = Session::open(index) else {
            continue;
        };
        let view = View::inspect(index, &d)?;
        if view.backup.is_some() {
            continue;
        }
        let mut choices = [None; COUNT];
        for (i, row) in view.rows.iter().enumerate() {
            if let Some(r) = row {
                choices[i] = r
                    .options
                    .iter()
                    .find(|&&v| Some(v) != r.current.effective())
                    .copied();
            }
        }
        let plan = view.plan(Some(choices))?;
        println!("{} • {} staged values", profile(index)?, plan.entries.len());
        assert!(stage(&mut d, &plan, false)?);
        assert!(stage(&mut d, &plan, true)?);
        drop(d);
        verify(&Session::open(index)?, &plan, true)?;
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
type Data = BTreeMap<u32, State>;
#[derive(Default)]
struct Disk {
    data: Data,
    saves: usize,
    fail_after_first: bool,
}
type Shared = Rc<RefCell<Disk>>;
struct Fake {
    disk: Shared,
    session: Data,
}
impl Fake {
    fn open(d: &Shared) -> Self {
        Self {
            disk: Rc::clone(d),
            session: d.borrow().data.clone(),
        }
    }
}
impl Driver for Fake {
    fn read(&self, id: u32) -> Result<State> {
        self.session.get(&id).copied().ok_or_else(conflict)
    }
    fn stage(&mut self, id: u32, state: State) -> Result<()> {
        self.session.insert(id, state);
        Ok(())
    }
    fn save(&mut self) -> Result<()> {
        let mut disk = self.disk.borrow_mut();
        disk.saves += 1;
        if std::mem::take(&mut disk.fail_after_first) {
            let (&id, &v) = self.session.iter().next().unwrap();
            disk.data.insert(id, v);
            return Err(ErrorKind::PermissionDenied.into());
        }
        disk.data = self.session.clone();
        Ok(())
    }
}
fn sample() -> View {
    let rows = items()
        .iter()
        .enumerate()
        .map(|(i, item)| {
            Some(Row {
                current: match i % 3 {
                    0 => State::User(97),
                    1 => State::Inherited(None),
                    _ => State::Factory(0),
                },
                options: item.options.to_vec(),
            })
        })
        .collect();
    View {
        index: 1,
        gpu: "Test".into(),
        version: 12345,
        rows,
        backup: None,
    }
}
#[test]
fn shader_selection_only_replaces_unlimited_in_base_profile() {
    let mut v = sample();
    v.rows[8].as_mut().unwrap().current = State::User(0);
    v.rows[9].as_mut().unwrap().current = State::User(u32::MAX);
    assert_eq!(v.shader_cache()[9], None);
    v.index = 0;
    let changes = v.shader_cache();
    assert_eq!(&changes[8..10], &[Some(1), Some(catalog::CACHE_DEFAULT)]);
    assert_eq!(v.plan(Some(changes)).unwrap().entries.len(), 2);
    v.rows[9].as_mut().unwrap().current = State::User(4096);
    v.rows[8] = None;
    assert!(v.shader_cache().iter().all(Option::is_none));
    assert!(!items()[9].supports(catalog::CACHE_DEFAULT, &[u32::MAX]));
    assert!(items()[9].supports(catalog::CACHE_DEFAULT, &[0, u32::MAX]));
}
fn fixture() -> (Backup, Shared) {
    let view = sample();
    let mut values = [None; COUNT];
    values[0] = Some(20);
    values[1] = Some(1);
    values[2] = Some(1);
    let b = view.plan(Some(values)).unwrap();
    let disk = Shared::default();
    disk.borrow_mut().data = b.entries.iter().map(|e| (e.id, e.before)).collect();
    (b, disk)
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
    let name = format!(r"Software\TRTweaks-Test-{:016x}", getrandom::u64().unwrap());
    let key = Key::create(HKEY_CURRENT_USER, &name, REG_OPTION_VOLATILE)?;
    Ok((Temp(name), key))
}
fn run(d: &Shared, k: &Key, b: &Backup, restore: bool) -> Result<()> {
    transact(&mut Fake::open(d), k, b, restore, || Ok(Fake::open(d)))
}

#[test]
fn backups_preserve_all_origins_and_are_profile_scoped() -> Result<()> {
    let (_tmp, k) = sandbox()?;
    let (b, d) = fixture();
    assert_ne!(backup_key(1, 12345)?, backup_key(1, 12346)?);
    let original = d.borrow().data.clone();
    run(&d, &k, &b, false)?;
    let raw = k.get(&backup_key(1, b.version)?)?.unwrap();
    assert_eq!(Backup::decode(&raw, 1, 12345)?, b);
    assert!(Backup::decode(&raw, 0, 12345).is_err());
    assert!(Backup::decode(&raw, 1, 12346).is_err());
    assert!(run(&d, &k, &b, false).is_err());
    assert!(k.get(&backup_key(2, b.version)?)?.is_none());
    verify(&Fake::open(&d), &b, false)?;
    run(&d, &k, &b, true)?;
    assert!(k.get(&backup_key(1, b.version)?)?.is_none());
    assert_eq!(d.borrow().data, original);
    assert_eq!(d.borrow().saves, 2);
    Ok(())
}
#[test]
fn partial_save_recovers_without_leaving_new_overrides() -> Result<()> {
    let (_tmp, k) = sandbox()?;
    let (b, d) = fixture();
    d.borrow_mut().fail_after_first = true;
    assert!(run(&d, &k, &b, false).is_err());
    verify(&Fake::open(&d), &b, true)?;
    assert_eq!(d.borrow().saves, 2);
    assert!(k.get(&backup_key(1, b.version)?)?.is_none());
    Ok(())
}
#[test]
fn conflicting_external_value_preserves_data_and_backup() -> Result<()> {
    let (_tmp, k) = sandbox()?;
    let (b, d) = fixture();
    run(&d, &k, &b, false)?;
    let e = &b.entries[2];
    d.borrow_mut().data.insert(e.id, State::User(14));
    let external = d.borrow().data.clone();
    assert!(run(&d, &k, &b, true).is_err());
    assert_eq!(d.borrow().data, external);
    assert_eq!(d.borrow().saves, 1);
    assert_eq!(k.get(&backup_key(1, b.version)?)?, Some(b.encode()?));
    d.borrow_mut().data.insert(e.id, e.before);
    run(&d, &k, &b, true)?;
    verify(&Fake::open(&d), &b, true)
}
#[test]
fn corrupted_unknown_and_duplicate_settings_are_rejected() -> Result<()> {
    let (b, _) = fixture();
    for i in 0..4 {
        let mut x = b.clone();
        match i {
            0 => x.entries[0].id = 0x12345678,
            1 => x.entries[0].after = 1234,
            2 => x.entries.push(x.entries[0].clone()),
            _ => x.entries.clear(),
        }
        assert!(Backup::decode(&x.encode()?, x.profile, x.version).is_err());
    }
    let mut raw = b.encode()?;
    raw.data.truncate(9);
    assert!(Backup::decode(&raw, b.profile, b.version).is_err());
    Ok(())
}
#[test]
fn selection_excludes_noops_unsupported_and_unlisted_values() {
    assert!(profile(255).is_err());
    let mut v = sample();
    let mut choices = [None; COUNT];
    assert!(v.plan(Some(choices)).is_err());
    choices[2] = Some(0);
    assert!(v.plan(Some(choices)).is_err());
    choices[0] = Some(20);
    assert_eq!(v.plan(Some(choices)).unwrap().entries.len(), 1);
    choices[0] = Some(1234);
    assert!(v.plan(Some(choices)).is_err());
    v.rows[0] = None;
    choices[0] = Some(20);
    assert!(v.plan(Some(choices)).is_err());
    assert!(State::Inherited(None).matches(State::Inherited(Some(1))));
    assert!(!State::User(1).matches(State::Inherited(Some(1))));
}
#[test]
fn catalog_is_unique_and_does_not_offer_unknown_nip_values() {
    let all = items();
    for (i, item) in all.iter().enumerate() {
        assert!(!all[..i].iter().any(|other| other.id == item.id));
        assert!(
            ![
                0x0005f543, 0x000f00ba, 0x000f00ff, 0x208f3f2e, 0x20403f79, 0x1075d972
            ]
            .contains(&item.id)
        );
        assert!(!item.supports(1234567, &[1234567]));
        assert!(!item.options.is_empty());
    }
}

#[test]
fn interrupted_restore_resumes_from_original_backup() -> Result<()> {
    let (_tmp, k) = sandbox()?;
    let (b, d) = fixture();
    let name = backup_key(b.profile, b.version)?;
    run(&d, &k, &b, false)?;
    d.borrow_mut().fail_after_first = true;
    assert!(run(&d, &k, &b, true).is_err());
    let saved = Backup::decode(&k.get(&name)?.unwrap(), b.profile, b.version)?;
    assert_eq!(saved, b);
    run(&d, &k, &saved, true)?;
    verify(&Fake::open(&d), &b, true)?;
    assert!(k.get(&name)?.is_none());
    Ok(())
}

#[test]
fn missing_backup_after_save_causes_rollback() -> Result<()> {
    let (_tmp, k) = sandbox()?;
    let (b, d) = fixture();
    let name = backup_key(b.profile, b.version)?;
    let mut first = true;
    let result = transact(&mut Fake::open(&d), &k, &b, false, || {
        if std::mem::take(&mut first) {
            k.replace(&name, Some(&b.encode()?), None)?;
        }
        Ok(Fake::open(&d))
    });
    assert!(result.is_err());
    assert_eq!(d.borrow().saves, 2);
    verify(&Fake::open(&d), &b, true)?;
    assert!(k.get(&name)?.is_none());
    Ok(())
}

#[test]
fn replaced_backup_after_save_is_not_overwritten() -> Result<()> {
    let (_tmp, k) = sandbox()?;
    let (b, d) = fixture();
    let name = backup_key(b.profile, b.version)?;
    let mut other = b.clone();
    other.entries.pop();
    let replacement = other.encode()?;
    let result = transact(&mut Fake::open(&d), &k, &b, false, || {
        k.replace(&name, Some(&b.encode()?), Some(&replacement))?;
        Ok(Fake::open(&d))
    });
    assert!(result.is_err());
    assert_eq!(d.borrow().saves, 1);
    assert_eq!(k.get(&name)?, Some(replacement));
    Ok(())
}

#[test]
#[ignore = "Writes the real NVIDIA Rocket League profile. Requires explicit opt-in, admin and game closed."]
fn hardware_drs_persistent_roundtrip() -> Result<()> {
    const INDEX: u8 = 3;
    if !admin::elevated()
        || profile(INDEX)? != "Rocket League"
        || std::env::var("TR_TEST_DRS_PROFILE").as_deref() != Ok("Rocket League")
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let _lock = super::super::geforce::tuning_lock()?;
    let inspect = || View::inspect(INDEX, &Session::open(INDEX)?);
    let before = inspect()?;
    println!(
        "Device {:?}, driver {}, existing backup {}",
        before.gpu,
        before.version,
        before.backup.is_some()
    );
    if before.backup.is_some() || std::env::var("TR_TEST_DRS_GPU").as_ref() != Ok(&before.gpu) {
        return Err(conflict());
    }
    let advanced = std::env::var("TR_TEST_DRS_ADVANCED").as_deref() == Ok("filters-141");
    let choices = if advanced {
        let mut selection = before.reduce_filters();
        let index = items().iter().position(|x| x.id == 0x10835002).unwrap();
        selection[index] = Some(141);
        selection
    } else {
        items().map(|item| match item.id {
            0x00738e8f => Some(0),
            0x1074c972 => Some(1),
            _ => None,
        })
    };
    let request = |v: &View, choices| -> Result<Request> {
        Ok(Request {
            index: INDEX,
            choices,
            stamp: admin::fingerprint(v)?,
        })
    };
    let plan = before.plan(Some(choices))?;
    if (advanced && (!plan.entries.iter().any(|e| e.id == 0x10835002) || plan.entries.len() < 2))
        || (!advanced && plan.entries.len() != 2)
    {
        return Err(Error::other(
            "Expected changes unavailable for this profile",
        ));
    }
    let original = admin::fingerprint(&before)?;
    let applied = execute_confirmed(&request(&before, Some(choices))?, &plan);
    // Defer errors until we have attempted cleanup via a freshly read backup.
    let checked = (|| -> Result<()> {
        let saved = inspect()?.plan(None)?;
        if saved != plan {
            return Err(conflict());
        }
        verify(&Session::open(INDEX)?, &saved, false)
    })();
    let restore = || -> Result<()> {
        let current = inspect()?;
        if current.backup.is_none() && admin::fingerprint(&current)? == original {
            return Ok(());
        }
        let saved = current.plan(None)?;
        if saved != plan {
            return Err(conflict());
        }
        execute_confirmed(&request(&current, None)?, &saved)
    };
    let restored = restore();
    if restored.is_err() {
        restore()?;
    }
    let final_view = inspect()?;
    assert_eq!(original, admin::fingerprint(&final_view)?);
    assert!(final_view.backup.is_none());
    println!("Apply {applied:?}, backup read {checked:?}, restore {restored:?}");
    applied?;
    checked?;
    restored?;
    println!(
        "{} • {} • saved, checked backup, restored and cleared {plan:?}",
        before.gpu,
        profile(INDEX)?
    );
    Ok(())
}

#[test]
fn preset_filters_driver_options_and_preserves_power() {
    use super::super::presets::Preset::*;
    let mut v = sample();
    for (p, n) in [(Performance, 20), (Balanced, 0), (Quality, 0xfffffff6)] {
        let choices = v.preset(p);
        assert_eq!(choices[0], Some(n));
        let plan = v.plan(Some(choices)).unwrap();
        assert!(plan.entries.iter().all(|c| matches!(
            c.id,
            0x00ce2691 | 0x0084cd70 | 0x00e73211 | 0x0019bb68 | 0x00198fff
        )));
    }
    v.rows[0] = None;
    assert_eq!(v.preset(Performance)[0], None);
    assert_eq!(v.preset(Clear), [None; COUNT]);
}

#[test]
#[ignore = "Tests presets in disposable NVIDIA sessions without SaveSettings"]
fn local_nv_presets() -> Result<()> {
    use super::super::presets::Preset::*;
    let mut tested = 0;
    for index in 0..PROFILES.len() as u8 {
        for p in [Performance, Balanced, Quality] {
            let Ok(mut d) = Session::open(index) else {
                continue;
            };
            let v = View::inspect(index, &d)?;
            let choices = v.preset(p);
            if v.backup.is_some() || choices.iter().all(Option::is_none) {
                continue;
            }
            let plan = v.plan(Some(choices))?;
            stage(&mut d, &plan, false)?;
            stage(&mut d, &plan, true)?;
            drop(d);
            verify(&Session::open(index)?, &plan, true)?;
            tested += 1;
        }
    }
    println!("NVIDIA preset roundtrips: {tested}");
    assert!(tested > 0);
    Ok(())
}

#[test]
fn advanced_filters_are_app_only_and_never_touch_power_or_frame_cap() {
    let mut v = sample();
    for (item, row) in items().iter().zip(&mut v.rows) {
        row.as_mut().unwrap().current = State::User(if item.id == 0x10d48a85 { 8 } else { 1 });
    }
    let plan = v.plan(Some(v.reduce_filters())).unwrap();
    assert_eq!(plan.entries.len(), 3);
    assert!(
        plan.entries
            .iter()
            .all(|c| matches!(c.id, 0x10d2bb16 | 0x10d48a85 | 0x1074c972) && c.after == 0)
    );
    v.index = 0;
    assert_eq!(v.reduce_filters(), [None; COUNT]);
}
