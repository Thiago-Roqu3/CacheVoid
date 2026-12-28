//! Individual changes to the active plan on mains power. Never write a DC index.
use super::*;
use crate::{library, performance::advanced::Review};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum AcSetting {
    Maximum,
    Boost,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Backup {
    plan: String,
    setting: AcSetting,
    original: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct Values {
    ac: u32,
    dc: u32,
}

trait Scheme {
    fn id(&self) -> String;
    fn read(&self, setting: AcSetting) -> io::Result<Values>;
    fn write(&self, setting: AcSetting, value: u32) -> io::Result<()>;
    fn activate(&self) -> io::Result<()>;
}

struct Active(GUID);
impl Active {
    fn ensure_active(&self) -> io::Result<()> {
        if active_id()? != self.id() {
            return Err(io::Error::other(
                "Plano de energia alterado. Atualize a análise.",
            ));
        }
        Ok(())
    }
}
impl Scheme for Active {
    fn id(&self) -> String {
        id_text(&self.0)
    }
    fn read(&self, setting: AcSetting) -> io::Result<Values> {
        self.ensure_active()?;
        let mut values = Values { ac: 0, dc: 0 };
        let key = setting.guid();
        // All GUIDs and output pointers remain valid for these synchronous calls.
        unsafe {
            check(PowerReadACValueIndex(
                null_mut(),
                &self.0,
                &PROCESSOR,
                &key,
                &mut values.ac,
            ))?;
            check(PowerReadDCValueIndex(
                null_mut(),
                &self.0,
                &PROCESSOR,
                &key,
                &mut values.dc,
            ))?;
        }
        Ok(values)
    }
    fn write(&self, setting: AcSetting, value: u32) -> io::Result<()> {
        self.ensure_active()?;
        check(unsafe {
            PowerWriteACValueIndex(null_mut(), &self.0, &PROCESSOR, &setting.guid(), value)
        })
    }
    fn activate(&self) -> io::Result<()> {
        self.ensure_active()?;
        check(unsafe { PowerSetActiveScheme(null_mut(), &self.0) })
    }
}

impl AcSetting {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Maximum => "PROCTHROTTLEMAX",
            Self::Boost => "PERFBOOSTMODE",
        }
    }
    fn guid(self) -> GUID {
        match self {
            Self::Maximum => MAXIMUM,
            Self::Boost => BOOST_MODE,
        }
    }
    fn target(self, value: u32) -> io::Result<u32> {
        match (self, value) {
            (Self::Maximum, 1..=100) => Ok(100),
            (Self::Boost, 0) => Ok(1),
            (Self::Boost, 1..=6) => Ok(value),
            _ => Err(io::ErrorKind::Unsupported.into()),
        }
    }
    fn label(self, value: u32) -> String {
        match self {
            Self::Maximum => format!("{value}%"),
            Self::Boost if value == 0 => crate::localized!("Desativado", "Disabled", "Desactivado"),
            Self::Boost if value == 1 => crate::localized!("Ativado", "Enabled", "Activado"),
            Self::Boost => crate::localized!("Modo {value}", "Mode {value}", "Modo {value}"),
        }
    }
    pub(crate) fn review(self, expected: Option<&Review>) -> io::Result<Review> {
        let _guard = expected.map(|_| super::super::power_lock()).transpose()?;
        let plan = Active(allocated_guid(|out| unsafe {
            PowerGetActiveScheme(null_mut(), out)
        })?);
        self.transact(&plan, expected)
    }
    fn transact(self, plan: &impl Scheme, expected: Option<&Review>) -> io::Result<Review> {
        let id = plan.id();
        let name = format!("ac-{id}-{}.json", self.key());
        let values = plan.read(self)?;
        let current = values.ac;
        let backup = library::load_protected_optional::<Backup>(&name, 1024)?;
        let target = match &backup {
            None => self.target(current)?,
            Some(old) => {
                let applied = self.target(old.original)?;
                if old.plan != id
                    || old.setting != self
                    || old.original == applied
                    || (current != applied && current != old.original)
                {
                    return Err(io::Error::other(
                        "O plano diverge do backup. Revise as opções de energia.",
                    ));
                }
                old.original
            }
        };
        let view = Review::new(self.label(current), self.label(target), backup.is_some())
            .scoped(format!("{id}/{}/{}", self.key(), values.dc));
        let Some(expected) = expected else {
            return Ok(view);
        };
        view.check(expected)?;
        if backup.is_none() {
            let saved = Backup {
                plan: id,
                setting: self,
                original: current,
            };
            library::save(&name, &saved)?;
            if library::load_protected_optional::<Backup>(&name, 1024)?.as_ref() != Some(&saved) {
                return Err(io::Error::other(
                    "Backup do plano não confirmado. Nenhum ajuste aplicado.",
                ));
            }
        }
        // Retain the recovery record on every failed or inconclusive operation.
        // Never undo a concurrent change by another configuration tool.
        let commit = |before: Values, after: u32, wrote: &mut bool| -> io::Result<()> {
            if plan.read(self)? != before {
                return Err(io::Error::other("Plano alterado antes da aplicação."));
            }
            if before.ac != after {
                plan.write(self, after)?;
                *wrote = true;
            }
            plan.activate()?;
            if plan.read(self)?
                != (Values {
                    ac: after,
                    ..before
                })
            {
                return Err(io::Error::other(
                    "O plano não confirmou os valores de tomada e bateria.",
                ));
            }
            Ok(())
        };
        let mut wrote = false;
        if let Err(e) = commit(values, target, &mut wrote) {
            if backup.is_none() && !wrote && plan.read(self).is_ok_and(|now| now == values) {
                std::fs::remove_file(library::data(&name)?)?;
                return Err(e);
            }
            if backup.is_none() && wrote {
                let changed = Values {
                    ac: target,
                    ..values
                };
                if plan.read(self).is_ok_and(|now| now == changed)
                    && commit(changed, current, &mut wrote).is_ok()
                {
                    std::fs::remove_file(library::data(&name)?)?;
                    return Err(io::Error::other(format!(
                        "{e} · Valor original restaurado."
                    )));
                }
            }
            return Err(io::Error::other(format!("{e} · Backup preservado.")));
        }
        if backup.is_some() {
            std::fs::remove_file(library::data(&name)?)?;
        }
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Fake {
        id: &'static str,
        ac: Cell<u32>,
        dc: Cell<u32>,
        failures: Cell<u32>,
        writes: Cell<u32>,
        external: Cell<Option<u32>>,
    }
    impl Fake {
        fn new(ac: u32) -> Self {
            Self {
                id: "test-plan",
                ac: Cell::new(ac),
                dc: Cell::new(45),
                failures: Cell::new(0),
                writes: Cell::new(0),
                external: Cell::new(None),
            }
        }
    }
    impl Scheme for Fake {
        fn id(&self) -> String {
            self.id.into()
        }
        fn read(&self, _: AcSetting) -> io::Result<Values> {
            Ok(Values {
                ac: self.ac.get(),
                dc: self.dc.get(),
            })
        }
        fn write(&self, setting: AcSetting, v: u32) -> io::Result<()> {
            let path = library::data(&format!("ac-{}-{}.json", self.id(), setting.key()))?;
            assert!(path.exists());
            self.writes.set(self.writes.get() + 1);
            self.ac.set(v);
            Ok(())
        }
        fn activate(&self) -> io::Result<()> {
            if let Some(value) = self.external.take() {
                self.ac.set(value);
            }
            if self.failures.get() > 0 {
                self.failures.set(self.failures.get() - 1);
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(())
        }
    }
    #[test]
    fn ac_rejects_plaintext_and_mismatched_records_without_writing() {
        let plan = Fake::new(100);
        let setting = AcSetting::Maximum;
        let name = "ac-test-plan-PROCTHROTTLEMAX.json";
        let file = library::data(name).unwrap();
        let mut record = Backup {
            plan: plan.id(),
            setting,
            original: 80,
        };
        std::fs::write(&file, serde_json::to_vec(&record).unwrap()).unwrap();
        assert!(setting.transact(&plan, None).is_err());
        record.plan = "other".into();
        library::save(name, &record).unwrap();
        assert!(setting.transact(&plan, None).is_err());
        record.plan = plan.id();
        record.setting = AcSetting::Boost;
        library::save(name, &record).unwrap();
        assert!(setting.transact(&plan, None).is_err());
        assert_eq!(plan.writes.get(), 0);
    }

    #[test]
    fn backup_apply_restore_preserves_battery() {
        for (item, before, after) in [(AcSetting::Maximum, 79, 100), (AcSetting::Boost, 0, 1)] {
            let plan = Fake::new(before);
            let view = item.transact(&plan, None).unwrap();
            item.transact(&plan, Some(&view)).unwrap();
            assert_eq!(plan.ac.get(), after);
            assert!(item.transact(&plan, Some(&view)).is_err());
            let restore = item.transact(&plan, None).unwrap();
            item.transact(&plan, Some(&restore)).unwrap();
            assert_eq!(plan.ac.get(), before);
            assert_eq!(plan.dc.get(), 45);
            assert_eq!(item.transact(&plan, None).unwrap(), view);
            assert_eq!(plan.writes.get(), 2);
        }
    }
    #[test]
    fn no_override_of_oem_boost_and_stale_snapshots() {
        for value in 1..=6 {
            let plan = Fake::new(value);
            let view = AcSetting::Boost.transact(&plan, None).unwrap();
            assert!(AcSetting::Boost.transact(&plan, Some(&view)).is_err());
            assert_eq!(plan.writes.get(), 0);
        }
        assert!(AcSetting::Maximum.target(101).is_err());
        assert!(AcSetting::Boost.target(9).is_err());
        let item = AcSetting::Maximum;
        let mut plan = Fake::new(75);
        let view = item.transact(&plan, None).unwrap();
        plan.id = "other";
        assert!(item.transact(&plan, Some(&view)).is_err());
        plan.id = "test-plan";
        plan.dc.set(40);
        assert!(item.transact(&plan, Some(&view)).is_err());
        plan.dc.set(45);
        plan.ac.set(80);
        assert!(item.transact(&plan, Some(&view)).is_err());
        assert_eq!(plan.writes.get(), 0);
    }
    #[test]
    fn failed_activation_recovers_and_failed_restore_keeps_backup() {
        let plan = Fake::new(90);
        let item = AcSetting::Maximum;
        let view = item.transact(&plan, None).unwrap();
        plan.failures.set(1);
        assert!(item.transact(&plan, Some(&view)).is_err());
        assert_eq!(plan.ac.get(), 90);
        assert_eq!(item.transact(&plan, None).unwrap(), view);
        item.transact(&plan, Some(&view)).unwrap();
        let undo = item.transact(&plan, None).unwrap();
        plan.failures.set(1);
        assert!(item.transact(&plan, Some(&undo)).is_err());
        let retry = item.transact(&plan, None).unwrap();
        item.transact(&plan, Some(&retry)).unwrap();
        assert_eq!(item.transact(&plan, None).unwrap(), view);
    }
    #[test]
    fn never_overwrite_a_concurrent_change() {
        let plan = Fake::new(60);
        let item = AcSetting::Maximum;
        let view = item.transact(&plan, None).unwrap();
        plan.external.set(Some(85));
        assert!(item.transact(&plan, Some(&view)).is_err());
        assert_eq!(plan.ac.get(), 85);
        assert!(item.transact(&plan, None).is_err());
        assert_eq!(plan.writes.get(), 1);
        assert!(
            library::data("ac-test-plan-PROCTHROTTLEMAX.json")
                .unwrap()
                .exists()
        );
    }
}
