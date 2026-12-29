use super::*;

use std::collections::HashMap;

#[derive(Default)]
struct Fake {
    settings: HashMap<String, Value>,
    machine: HashMap<String, Value>,
    source: String,
    writes: usize,
    fail: Option<String>,
    missing: Option<Product>,
}

impl Registry for Fake {
    fn installed(&self, app: Product) -> bool {
        Some(app) != self.missing
    }
    fn read(&self, rule: Rule, machine: bool) -> io::Result<Value> {
        let values = if machine {
            &self.machine
        } else {
            &self.settings
        };
        Ok(values.get(&rule.key()).cloned().unwrap_or(Value::Missing))
    }
    fn source(&self, rule: Rule) -> io::Result<Option<String>> {
        Ok(matches!(rule.goal, Goal::Startup).then(|| crate::sha256_hex(self.source.as_bytes())))
    }
    fn write(&mut self, rule: Rule, value: &Value) -> io::Result<()> {
        self.writes += 1;
        if self.fail.as_ref() == Some(&rule.key()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if value == &Value::Missing {
            self.settings.remove(&rule.key());
        } else {
            self.settings.insert(rule.key(), value.clone());
        }
        Ok(())
    }
}
fn local<R: Registry>(reg: &mut R, changes: &[Change], undo: bool) -> io::Result<()> {
    let backup = load()?;
    for change in changes {
        assert!(
            backup.contains(change),
            "journal must precede the first write"
        );
        let _ = apply_one(reg, change, undo);
    }
    Ok(())
}

fn rule_by_name(name: &str) -> Rule {
    *RULES.iter().find(|r| r.name == name).unwrap()
}

#[test]
fn all_products_round_trip_and_second_click_is_idempotent() -> io::Result<()> {
    let mut reg = Fake::default();
    reg.settings
        .insert(rule_by_name("State").key(), Value::Number(2));
    reg.settings
        .insert(format!(r"{SPOTIFY_TASK}\State"), Value::Number(2));
    reg.settings.insert(
        rule_by_name("Spotify").key(),
        Value::Startup([2, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]),
    );
    let old = reg.settings.clone();
    let report = run_with(&mut reg, false, local)?;
    assert!(
        report
            .apps
            .iter()
            .all(|c| c.changed > 0 && c.blocked.is_empty())
    );
    assert_eq!(reg.writes, RULES.len());
    let journal = load()?;
    assert_eq!(journal.len(), RULES.len());
    let raw = std::fs::read(library::data(RECORD)?)?;
    assert!(raw.starts_with(b"TRT\0DPAPI"));
    let report = run_with(&mut reg, false, local)?;
    assert!(report.apps.iter().all(|c| c.changed == 0 && c.ready > 0));
    assert_eq!(journal, load()?);
    assert_eq!(reg.writes, RULES.len());
    let restored = run_with(&mut reg, true, local)?;
    assert!(restored.apps.iter().all(|c| c.blocked.is_empty()));
    assert_eq!(old, reg.settings);
    assert!(!has_backup());
    Ok(())
}

#[test]
fn machine_policies_prior_values_and_unknown_formats_are_preserved() -> io::Result<()> {
    let mut reg = Fake {
        missing: Some(OneDrive),
        ..Default::default()
    };
    reg.machine
        .insert(rule_by_name("DiagnosticData").key(), Value::Number(1));
    reg.machine
        .insert(rule_by_name("BraveP3AEnabled").key(), Value::Number(0));
    reg.settings
        .insert(rule_by_name("EnableFeedback").key(), Value::Number(1));
    reg.settings
        .insert(rule_by_name("Discord").key(), Value::Other);
    reg.settings
        .insert(rule_by_name("State").key(), Value::Number(4));
    let old = reg.settings.clone();
    let report = run_with(&mut reg, false, local)?;
    assert_eq!(report.apps[Edge as usize].blocked.len(), 1);
    assert_eq!(report.apps[Code as usize].blocked.len(), 1);
    assert_eq!(report.apps[Teams as usize].blocked.len(), 1);
    assert_eq!(report.apps[Discord as usize].blocked.len(), 1);
    assert_eq!(report.apps[Brave as usize].ready, 1);
    assert!(!report.apps[OneDrive as usize].detected);
    assert!(
        !reg.settings
            .contains_key(&rule_by_name("DiagnosticData").key())
    );
    assert!(
        !reg.settings
            .contains_key(&rule_by_name("BraveP3AEnabled").key())
    );
    assert!(
        !reg.settings
            .contains_key(&rule_by_name("DisablePauseOnMeteredNetwork").key())
    );
    run_with(&mut reg, true, local)?;
    assert_eq!(reg.settings, old);
    Ok(())
}

#[test]
fn partial_failure_external_drift_and_retry() -> io::Result<()> {
    let key = rule_by_name("DiagnosticData").key();
    let mut reg = Fake {
        fail: Some(key.clone()),
        ..Default::default()
    };
    let result = run_with(&mut reg, false, local)?;
    assert_eq!(result.apps[Edge as usize].blocked.len(), 1);
    assert!(load()?.iter().all(|c| c.key != key));
    reg.fail = None;
    run_with(&mut reg, false, local)?;
    assert_eq!(reg.settings[&key], Value::Number(0));
    reg.settings.insert(key.clone(), Value::Number(2));
    reg.source = "another command".to_owned();
    let result = run_with(&mut reg, true, local)?;
    assert_eq!(result.apps[Edge as usize].blocked.len(), 1);
    assert_eq!(result.apps[Spotify as usize].blocked.len(), 1);
    assert_eq!(reg.settings[&key], Value::Number(2));
    assert!(has_backup());
    reg.source.clear();
    reg.settings.insert(key, Value::Number(0));
    run_with(&mut reg, true, local)?;
    assert!(reg.settings.is_empty() && !has_backup());
    Ok(())
}

#[test]
fn cancellation_and_tampered_journal_do_not_write() -> io::Result<()> {
    let mut reg = Fake::default();
    let result = run_with(&mut reg, false, |_, _, _| {
        Err(io::ErrorKind::Interrupted.into())
    })?;
    assert!(result.interrupted && !has_backup());
    assert_eq!(reg.writes, 0);
    let mut bad = Change {
        key: rule_by_name("DiagnosticData").key(),
        old: Value::Missing,
        new: Value::Number(1),
        source: None,
    };
    assert!(bad.rule().is_err());
    bad.key = "untrusted".to_string();
    save(&[bad])?;
    assert!(run_with(&mut reg, true, local).is_err());
    assert!(run_with(&mut reg, false, local).is_err());
    assert_eq!(reg.writes, 0);
    Ok(())
}

#[test]
fn windows_registry_round_trip_in_disposable_branch() -> io::Result<()> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    struct Scratch(String);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let path: Vec<u16> = self.0.encode_utf16().chain([0]).collect();
            unsafe {
                RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr());
            }
        }
    }
    let scratch = Scratch(format!(
        r"Software\TRTweaks-Apps-Test-{:016x}",
        getrandom::u64().unwrap()
    ));
    let mut reg = Windows {
        sandbox: Some(scratch.0.clone()),
    };
    let task = rule_by_name("State");
    reg.write(task, &Value::Number(2))?;
    let approval = rule_by_name("Discord");
    let marker = Value::Startup([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    reg.write(approval, &marker)?;
    assert_eq!(reg.read(approval, false)?, marker);
    let result = run_with(&mut reg, false, local)?;
    assert_eq!(result.apps[Brave as usize].changed, 7);
    assert_eq!(result.apps[Edge as usize].changed, 6);
    assert_eq!(result.apps[Teams as usize].changed, 1);
    assert_eq!(result.apps[Spotify as usize].changed, 0);
    assert_eq!(reg.read(rule_by_name("TelemetryLevel"), false)?, Value::Off);
    assert_eq!(
        reg.read(rule_by_name("SendTelemetry"), false)?,
        Value::Number(3)
    );
    for &r in RULES.iter().filter(|r| r.policy()) {
        assert!(r.satisfied(&reg.read(r, false)?));
    }
    run_with(&mut reg, true, local)?;
    assert!(!has_backup());
    for &r in RULES.iter().filter(|r| r.policy()) {
        assert_eq!(reg.read(r, false)?, Value::Missing);
    }
    assert_eq!(reg.read(task, false)?, Value::Number(2));
    assert_eq!(reg.read(approval, false)?, marker);
    Ok(())
}

#[test]
fn admin_recomputes_the_exact_policies_and_rejects_drift() -> io::Result<()> {
    let mut reg = Fake::default();
    run_with(&mut reg, false, |reg, pending, undo| {
        let mut journal = load()?;
        journal.reverse();
        let hash = admin::fingerprint(&policy_changes(pending))?;
        let plan = reviewed_policies(reg, &journal, undo, &hash)?;
        assert_eq!(plan.len(), 18);
        assert!(plan.iter().all(|c| c.rule().unwrap().policy()));
        assert!(reviewed_policies(reg, &journal, undo, "mismatch").is_err());
        reg.machine
            .insert(rule_by_name("DiagnosticData").key(), Value::Number(1));
        assert!(reviewed_policies(reg, &journal, undo, &hash).is_err());
        reg.machine.clear();
        local(reg, pending, undo)
    })?;
    let journal = load()?;
    let hash = admin::fingerprint(&policy_changes(&journal))?;
    let undo = reviewed_policies(&reg, &journal, true, &hash)?;
    assert_eq!(undo.len(), 18);
    run_with(&mut reg, true, local)?;
    Ok(())
}

#[test]
#[ignore = "Read-only inspection of supported apps on this Windows installation"]
fn inspect_local_apps() -> io::Result<()> {
    let reg = Windows::default();
    for app in Product::LIST {
        if !reg.installed(app) {
            println!("{}: not detected", app.name());
            continue;
        }
        let mut counts = [0; 4];
        for &rule in RULES.iter().filter(|r| r.app == app) {
            let status = match review(&reg, rule, None, false) {
                Ok(Review::Ready) => 0,
                Ok(Review::Pending(_)) => 1,
                Ok(Review::Skip) => 2,
                Err(_) => 3,
            };
            counts[status] += 1;
        }
        println!(
            "{}: existing={} proposed={} no entry={} preserved={}",
            app.name(),
            counts[0],
            counts[1],
            counts[2],
            counts[3]
        );
    }
    Ok(())
}
