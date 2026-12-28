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
        [Some(20), Some(90), Some(0)]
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
    use energy::profile::adaptive::{Hardware, Mode, Preview};
    let hw = Hardware {
        supported: true,
        ..Hardware::default()
    };
    let path = library::data("cpu-adaptive-v1.json").unwrap();
    let min = independent_read(&plan, "PROCTHROTTLEMIN");
    let max = independent_read(&plan, "PROCTHROTTLEMAX");
    let epp = independent_read(&plan, "PERFEPP");
    for mode in [
        Mode::Auto,
        Mode::Balanced,
        Mode::Efficiency,
        Mode::Performance,
    ] {
        let preview = Preview::read(hw, mode).unwrap();
        assert!(!preview.undo && !path.try_exists().unwrap());
        preview.commit().unwrap();
        assert!(
            std::fs::read(&path)
                .unwrap()
                .starts_with(b"TRT\x00DPAPI\x01")
        );
        let after = energy::profile::cpu_values().unwrap();
        assert_eq!(after[1], initial[1]);
        assert_eq!(after[0][2..4], initial[0][2..4]);
        let target = match mode {
            Mode::Auto => 15,
            Mode::Balanced => 35,
            Mode::Efficiency => 60,
            Mode::Performance => 0,
        };
        assert_eq!(independent_read(&plan, "PROCTHROTTLEMIN"), [5, min[1]]);
        assert_eq!(
            independent_read(&plan, "PROCTHROTTLEMAX"),
            [if mode == Mode::Performance { 100 } else { 90 }, max[1]]
        );
        assert_eq!(independent_read(&plan, "PERFEPP"), [target, epp[1]]);
        assert!(preview.commit().is_err());
        let undo = Preview::read(hw, Mode::Auto).unwrap();
        assert!(undo.undo && undo.mode() == mode);
        undo.commit().unwrap();
        assert!(!path.try_exists().unwrap());
        assert_eq!(energy::profile::cpu_values().unwrap(), initial);
        assert_eq!(independent_read(&plan, "PROCTHROTTLEMIN"), min);
        assert_eq!(independent_read(&plan, "PROCTHROTTLEMAX"), max);
        assert_eq!(independent_read(&plan, "PERFEPP"), epp);
        println!("Adaptive {mode:?} {after:?}, restored and verified");
    }
}
