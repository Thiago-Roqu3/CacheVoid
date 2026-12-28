//! Run only through scripts/test-cpu-plan.ps1. It owns the disposable plan,
//! restores the initial scheme even if this test process exits abnormally,
//! and compares every exposed setting with the pre-test snapshot.
use super::*;
use crate::library;
use std::process::Command;

fn independent_read(plan: &str, key: &str) -> [u32; 2] {
    let output = Command::new(crate::performance::system_file("powercfg.exe").unwrap())
        .args(["/qh", plan, "SUB_PROCESSOR", key])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let mut numbers = text
        .split_ascii_whitespace()
        .rev()
        .filter_map(|s| u32::from_str_radix(s.strip_prefix("0x")?, 16).ok());
    let dc = numbers.next().expect("powercfg DC");
    let ac = numbers.next().expect("powercfg AC");
    [ac, dc]
}

#[test]
#[ignore = "Live AC changes on a disposable, active duplicate. Run scripts/test-cpu-plan.ps1."]
fn temporary_ac_roundtrip() {
    let Ok(plan) = std::env::var("TRTWEAKS_TEST_AC_SCHEME") else {
        return;
    };
    let original = std::env::var("TRTWEAKS_TEST_AC_ORIGINAL").unwrap();
    assert_ne!(plan, original);
    assert_eq!(plan.len(), 36);
    let initial = energy::profile::cpu_values().unwrap();
    assert_eq!(
        [initial[0][0], initial[0][1], initial[0][3]],
        [Some(5), Some(90), Some(0)]
    );
    for (setting, column, from, to) in [
        (AcSetting::Maximum, 1, 90, 100),
        (AcSetting::Boost, 3, 0, 1),
    ] {
        let item = Ac(setting);
        let name = format!("ac-{plan}-{}.json", item.key());
        let backup = library::data(&name).unwrap();
        let dc = initial[1][column].unwrap();
        let scope = format!("{plan}/{}/{dc}", item.key());
        let before = item.inspect().unwrap();
        assert_eq!(before.scope.as_deref(), Some(scope.as_str()));
        assert!(!before.undo && before.can_apply() && !backup.exists());
        assert_eq!(independent_read(&plan, item.key()), [from, dc]);
        item.apply(&before).unwrap();
        let mut changed = initial;
        changed[0][column] = Some(to);
        assert_eq!(energy::profile::cpu_values().unwrap(), changed);
        assert_eq!(independent_read(&plan, item.key()), [to, dc]);
        assert!(
            std::fs::read(&backup)
                .unwrap()
                .starts_with(b"TRT\x00DPAPI\x01")
        );
        let saved = library::load_protected_optional::<serde_json::Value>(&name, 1024)
            .unwrap()
            .unwrap();
        assert_eq!(saved["plan"], plan);
        assert_eq!(saved["original"], from);
        let undo = item.inspect().unwrap();
        assert_eq!(undo.scope, before.scope);
        assert!(undo.undo && undo.after == before.before && undo.before == before.after);
        item.apply(&undo).unwrap();
        assert_eq!(energy::profile::cpu_values().unwrap(), initial);
        assert_eq!(independent_read(&plan, item.key()), [from, dc]);
        assert_eq!(item.inspect().unwrap(), before);
        assert!(!backup.try_exists().unwrap());
        println!(
            "{} AC {from} -> {to} -> {from}, DC {dc} unchanged, DPAPI backup verified and closed",
            item.key()
        );
    }
}
