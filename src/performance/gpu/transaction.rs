//! Shared rollback for drivers that commit every setter immediately.
use super::registry::{Key, Value, check, conflict};
use crate::localized as tr;
use serde::{Deserialize, Serialize};
use std::io::{Error, Result};
use windows_sys::Win32::System::Registry::RegFlushKey;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change<T> {
    pub id: u32,
    pub before: T,
    pub after: T,
}
pub(super) trait Driver<T: Copy + Eq> {
    fn read(&self, id: u32) -> Result<T>;
    fn write(&mut self, id: u32, value: T) -> Result<()>;
}
pub(super) fn verify<T: Copy + Eq>(
    driver: &impl Driver<T>,
    changes: &[Change<T>],
    restore: bool,
) -> Result<()> {
    for c in changes {
        let expected = if restore { c.before } else { c.after };
        if driver.read(c.id)? != expected {
            return Err(conflict());
        }
    }
    Ok(())
}
fn undo<T: Copy + Eq>(driver: &mut impl Driver<T>, changes: &[Change<T>]) -> Result<()> {
    // Check the whole selection before touching any externally edited value.
    for c in changes {
        let value = driver.read(c.id)?;
        if value != c.before && value != c.after {
            return Err(conflict());
        }
    }
    for c in changes.iter().rev() {
        let current = driver.read(c.id)?;
        if current == c.before {
            continue;
        }
        if current != c.after {
            return Err(conflict());
        }
        driver.write(c.id, c.before)?;
        if driver.read(c.id)? != c.before {
            return Err(conflict());
        }
    }
    Ok(())
}
pub(super) fn transact<T: Copy + Eq, D: Driver<T>>(
    store: &Key,
    key: &str,
    raw: Value,
    changes: &[Change<T>],
    restore: bool,
    mut open: impl FnMut() -> Result<D>,
) -> Result<()> {
    if changes.is_empty() {
        return Err(conflict());
    }
    let check_backup = || -> Result<()> {
        if store.get(key)?.as_ref() != Some(&raw) {
            return Err(conflict());
        }
        Ok(())
    };
    if restore {
        check_backup()?;
        undo(&mut open()?, changes)?;
        verify(&open()?, changes, true)?;
        return store.replace(key, Some(&raw), None);
    }
    let mut driver = open()?;
    verify(&driver, changes, true)?;
    store.replace(key, None, Some(&raw))?;
    if let Err(e) = check(unsafe { RegFlushKey(store.0) }) {
        store.replace(key, Some(&raw), None)?;
        return Err(e);
    }
    let mut attempted = 0;
    let applied = (|| -> Result<()> {
        for c in changes {
            check_backup()?;
            if driver.read(c.id)? != c.before {
                return Err(conflict());
            }
            attempted += 1;
            driver.write(c.id, c.after)?;
            if driver.read(c.id)? != c.after {
                return Err(conflict());
            }
        }
        drop(driver);
        verify(&open()?, changes, false)?;
        check_backup()
    })();
    if let Err(err) = applied {
        let rollback = (|| -> Result<()> {
            if store.get(key)?.is_none() {
                store.replace(key, None, Some(&raw))?;
                check(unsafe { RegFlushKey(store.0) })?;
            }
            check_backup()?;
            let touched = &changes[..attempted];
            undo(&mut open()?, touched)?;
            verify(&open()?, touched, true)?;
            store.replace(key, Some(&raw), None)
        })();
        if rollback.is_err() {
            return Err(Error::other(tr!(
                "3D • Reversão não confirmada. Confira os ajustes e o backup.",
                "3D • Rollback not verified. Check settings and backup.",
                "3D • Reversión sin verificar. Comprueba los ajustes y el respaldo."
            )));
        }
        return Err(err);
    }
    Ok(())
}
