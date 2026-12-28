use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};
type Values = BTreeMap<(String, bool), u32>;
#[derive(Default)]
struct Mock {
    map: RefCell<Values>,
    count: Cell<usize>,
    fail: Cell<usize>,
    changed: Cell<bool>,
}
impl Mock {
    fn put(&self, k: GUID, dc: bool, value: u32) {
        self.map.borrow_mut().insert((id_text(&k), dc), value);
    }
    fn new() -> Self {
        let m = Self::default();
        for dc in [false, true] {
            for (k, v) in [
                (MINIMUM, 80),
                (MAXIMUM, 90),
                (CLASS1_MINIMUM, 55),
                (CLASS1_MAXIMUM, 100),
                (ENERGY_PREFERENCE, 40),
                (CLASS1_PREFERENCE, 30),
                (LONG, 1),
                (SHORT, 3),
                (AUTONOMOUS, 1),
                (PARKING_MIN, 80),
                (BOOST_MODE, 2),
            ] {
                m.put(k, dc, v);
            }
        }
        m
    }
}
impl Plan for Mock {
    fn id(&self) -> io::Result<String> {
        Ok(if self.changed.get() { "other" } else { "plan" }.into())
    }
    fn get(&self, k: GUID, dc: bool) -> io::Result<Option<u32>> {
        Ok(self.map.borrow().get(&(id_text(&k), dc)).copied())
    }
    fn set(&self, d: Delta, value: u32) -> io::Result<()> {
        self.count.set(self.count.get() + 1);
        self.put(d.key.spec().0, d.battery, value);
        if self.count.get() == self.fail.get() {
            return Err(conflict());
        }
        Ok(())
    }
    fn activate(&self) -> io::Result<()> {
        Ok(())
    }
}
const MOBILE: Hardware = Hardware {
    supported: true,
    mobile: true,
    hybrid: true,
    uma: true,
};
#[test]
fn notebook_profiles_restore_both_sources_and_preserve_oem_limits() {
    for mode in [
        Mode::Auto,
        Mode::Performance,
        Mode::Balanced,
        Mode::Efficiency,
    ] {
        let p = Mock::new();
        let initial = p.map.borrow().clone();
        let b = Backup::build(&p, MOBILE, mode, false).unwrap();
        b.apply(&p, &b.validate(&p).unwrap(), false, &mut 0)
            .unwrap();
        assert_eq!(p.get(MAXIMUM, true).unwrap(), Some(90));
        assert_eq!(p.get(LONG, false).unwrap(), Some(5));
        assert_eq!(p.get(SHORT, true).unwrap(), Some(3));
        assert_eq!(p.get(PARKING_MIN, false).unwrap(), Some(80));
        assert_eq!(p.get(BOOST_MODE, true).unwrap(), Some(2));
        assert_eq!(p.get(CLASS1_MINIMUM, true).unwrap(), Some(5));
        assert!(p.get(ENERGY_PREFERENCE, true).unwrap().unwrap() >= 65);
        b.apply(&p, &b.validate(&p).unwrap(), true, &mut 0).unwrap();
        assert_eq!(*p.map.borrow(), initial);
    }
}
#[test]
fn failed_write_rolls_back_and_partial_undo_resumes() {
    let p = Mock::new();
    let b = Backup::build(&p, MOBILE, Mode::Auto, false).unwrap();
    let initial = b.validate(&p).unwrap();
    let mut n = 0;
    p.fail.set(3);
    assert!(b.apply(&p, &initial, false, &mut n).is_err());
    assert_eq!(n, 3);
    b.rollback(&p, n).unwrap();
    assert_eq!(initial, b.validate(&p).unwrap());
    b.apply(&p, &initial, false, &mut n).unwrap();
    p.fail.set(p.count.get() + 2);
    assert!(b.apply(&p, &b.validate(&p).unwrap(), true, &mut n).is_err());
    b.apply(&p, &b.validate(&p).unwrap(), true, &mut n).unwrap();
    assert_eq!(initial, b.validate(&p).unwrap());
}
#[test]
fn external_edit_and_invalid_backup_do_not_write() {
    let p = Mock::new();
    let mut b = Backup::build(&p, MOBILE, Mode::Balanced, false).unwrap();
    let initial = b.validate(&p).unwrap();
    p.changed.set(true);
    assert!(b.apply(&p, &initial, false, &mut 0).is_err());
    p.changed.set(false);
    p.put(MINIMUM, false, 5);
    assert!(b.rollback(&p, 0).is_err());
    p.put(MINIMUM, false, 37);
    assert!(b.apply(&p, &initial, false, &mut 0).is_err());
    p.put(MINIMUM, false, 80);
    b.changes.push(b.changes[0]);
    assert!(b.validate(&p).is_err());
    b.changes.pop();
    b.changes[0].after = 101;
    assert!(b.validate(&p).is_err());
    assert_eq!(p.count.get(), 0);
}
#[test]
fn no_epp_without_autonomy_or_overlapping_max_backup() {
    let p = Mock::new();
    p.put(AUTONOMOUS, false, 0);
    let b = Backup::build(&p, MOBILE, Mode::Performance, true).unwrap();
    assert!(
        !b.changes
            .iter()
            .any(|d| !d.battery && matches!(d.key, Epp | Epp1 | Max))
    );
    assert!(Backup::build(&p, Hardware::default(), Mode::Auto, false).is_err());
    assert_eq!(Epp.target(MOBILE, Mode::Auto, true, 93), None);
    assert_eq!(Min.target(MOBILE, Mode::Auto, false, 101), None);
}
#[test]
fn rejects_plaintext_recovery() {
    let b = Backup::build(&Mock::new(), MOBILE, Mode::Balanced, false).unwrap();
    std::fs::write(
        library::data(STORE).unwrap(),
        serde_json::to_vec(&b).unwrap(),
    )
    .unwrap();
    assert!(load().is_err());
}
#[test]
fn desktop_keeps_dc_and_limits() {
    let hw = Hardware {
        supported: true,
        ..Default::default()
    };
    for mode in [
        Mode::Auto,
        Mode::Performance,
        Mode::Balanced,
        Mode::Efficiency,
    ] {
        for key in [Min, Max, Epp, Min1, Epp1, Schedule, Brief] {
            assert_eq!(key.target(hw, mode, true, 60), None);
        }
        assert_eq!(Min.target(hw, mode, false, 100), Some(5));
        assert_eq!(Min.target(hw, mode, false, 2), None);
        assert_eq!(Schedule.target(hw, mode, false, 1), None);
    }
    assert_eq!(Max.target(hw, Mode::Auto, false, 85), None);
    assert_eq!(Max.target(hw, Mode::Performance, false, 85), Some(100));
}
