//! Global Intel 3D settings. IGCL commits each setter immediately.
mod catalog;
mod native;
mod panel;
#[cfg(test)]
mod tests;
use super::registry::{Key, Value, check, conflict};
use crate::{admin, localized as tr};
use catalog::*;
use native::Session;
pub(super) use panel::Panel;
use serde::{Deserialize, Serialize};
use std::io::{Error, ErrorKind, Result};
use windows_sys::Win32::System::Registry::*;

const STORE: &str = r"SOFTWARE\TR Tweaks\Intel\3D";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Adapter {
    name: String,
    version: u64,
    device: u32,
    subsystem: u32,
    address: u32,
    integrated: bool,
}
impl Adapter {
    fn key(&self) -> String {
        format!(
            "{:08x}-{:08x}-{:06x}-{}-{:016x}",
            self.device, self.subsystem, self.address, self.integrated as u8, self.version
        )
    }
    fn label(&self) -> String {
        let kind = if self.integrated {
            tr!("Integrada", "Integrated", "Integrada")
        } else {
            tr!("Dedicada", "Discrete", "Dedicada")
        };
        format!(
            "{} • {kind} • PCI {:02X}:{:02X}.{}",
            self.name,
            self.address >> 16,
            (self.address >> 8) & 255,
            self.address & 255
        )
    }
}
#[derive(Clone, Copy, Serialize)]
struct Row {
    cap: Cap,
    current: Setting,
}
type Rows = [Option<Row>; COUNT];
type Choices = [Option<Setting>; COUNT];
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    adapter: Adapter,
    stamp: String,
    choices: Option<Choices>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    id: u32,
    before: Setting,
    after: Setting,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    adapter: Adapter,
    changes: Vec<Change>,
}
impl Backup {
    fn encode(&self) -> Result<Value> {
        Ok(Value {
            kind: REG_BINARY,
            data: serde_json::to_vec(self)?,
        })
    }
    fn decode(raw: &Value, adapter: &Adapter) -> Result<Self> {
        if raw.kind != REG_BINARY {
            return Err(conflict());
        }
        let b: Self = serde_json::from_slice(&raw.data)?;
        if b.adapter != *adapter
            || !(1..=COUNT).contains(&b.changes.len())
            || b.changes.iter().enumerate().any(|(i, c)| {
                !IDS.contains(&c.id) || b.changes[..i].iter().any(|other| other.id == c.id)
            })
        {
            return Err(conflict());
        }
        Ok(b)
    }
}
#[derive(Serialize)]
struct View {
    adapter: Adapter,
    rows: Rows,
    backup: Option<Backup>,
}
impl View {
    fn preset(&self, p: super::presets::Preset) -> Choices {
        let mut choices = [None; COUNT];
        for (i, id) in IDS.into_iter().enumerate() {
            let Some(target) = p.pick(match id {
                5 => [0, 1, 2],
                3 => [0, 0, 16],
                0 => [3, 1, 2],
                _ => continue,
            }) else {
                continue;
            };
            choices[i] = Some(Setting::on(target as i32));
            if self.plan(Some(choices)).is_err() {
                choices[i] = None;
            }
        }
        choices
    }
    fn inspect(d: &Session) -> Result<Self> {
        let adapter = d.adapter.clone();
        let saved = match Key::open(HKEY_LOCAL_MACHINE, STORE, KEY_QUERY_VALUE) {
            Ok(k) => k.get(&adapter.key())?,
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let backup = saved
            .as_ref()
            .map(|v| Backup::decode(v, &adapter))
            .transpose()?;
        Ok(Self {
            adapter,
            rows: d.rows(),
            backup,
        })
    }
    fn plan(&self, choices: Option<Choices>) -> Result<Backup> {
        let b = match (&self.backup, choices) {
            (Some(saved), None) => saved.clone(),
            (None, Some(selection)) => {
                let mut changes = Vec::new();
                for (i, x) in selection.into_iter().enumerate() {
                    if let Some(after) = x {
                        let before = self.rows[i].ok_or_else(conflict)?.current;
                        changes.push(Change {
                            id: IDS[i],
                            before,
                            after,
                        });
                    }
                }
                if changes.is_empty() {
                    return Err(ErrorKind::InvalidInput.into());
                }
                Backup {
                    adapter: self.adapter.clone(),
                    changes,
                }
            }
            _ => return Err(conflict()),
        };
        for c in &b.changes {
            let i = IDS.iter().position(|&id| id == c.id).ok_or_else(conflict)?;
            let row = self.rows[i].ok_or_else(conflict)?;
            if !row.cap.accepts(c.id, c.before)
                || !row.cap.choices(c.id, c.before).contains(&c.after)
                || (row.current != c.before && row.current != c.after)
            {
                return Err(conflict());
            }
            // Neither the forward nor the reverse path may silently disable
            // another setting. Unknown peers are treated as potential conflicts.
            let mut blocked = row.cap.conflicts;
            for (j, &id) in IDS.iter().enumerate() {
                if let Some(peer) = self.rows[j]
                    && !peer.current.active(id)
                    && !b
                        .changes
                        .iter()
                        .any(|e| e.id == id && (e.before.active(id) || e.after.active(id)))
                {
                    blocked &= !(1u64 << id);
                }
            }
            if blocked != 0 {
                return Err(conflict());
            }
        }
        Ok(b)
    }
}

trait Driver {
    fn read(&self, id: u32) -> Result<Setting>;
    fn write(&mut self, id: u32, value: Setting) -> Result<()>;
}
fn verify(driver: &impl Driver, changes: &[Change], restore: bool) -> Result<()> {
    for c in changes {
        let expected = if restore { c.before } else { c.after };
        if driver.read(c.id)? != expected {
            return Err(conflict());
        }
    }
    Ok(())
}
fn undo(driver: &mut impl Driver, changes: &[Change]) -> Result<()> {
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
fn transact<D: Driver>(
    store: &Key,
    b: &Backup,
    restore: bool,
    mut open: impl FnMut() -> Result<D>,
) -> Result<()> {
    let key = &b.adapter.key();
    let raw = b.encode()?;
    let check_backup = || -> Result<()> {
        if store.get(key)?.as_ref() != Some(&raw) {
            return Err(conflict());
        }
        Ok(())
    };
    if restore {
        check_backup()?;
        undo(&mut open()?, &b.changes)?;
        verify(&open()?, &b.changes, true)?;
        return store.replace(key, Some(&raw), None);
    }
    let mut driver = open()?;
    verify(&driver, &b.changes, true)?;
    store.replace(key, None, Some(&raw))?;
    if let Err(e) = check(unsafe { RegFlushKey(store.0) }) {
        store.replace(key, Some(&raw), None)?;
        return Err(e);
    }
    let mut attempted = 0;
    let applied = (|| -> Result<()> {
        for c in &b.changes {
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
        verify(&open()?, &b.changes, false)?;
        check_backup()
    })();
    if let Err(err) = applied {
        let rollback = (|| -> Result<()> {
            if store.get(key)?.is_none() {
                store.replace(key, None, Some(&raw))?;
                check(unsafe { RegFlushKey(store.0) })?;
            }
            check_backup()?;
            let touched = &b.changes[..attempted];
            undo(&mut open()?, touched)?;
            verify(&open()?, touched, true)?;
            store.replace(key, Some(&raw), None)
        })();
        if rollback.is_err() {
            return Err(Error::other(tr!(
                "Intel • Reversão não confirmada. Confira os ajustes e o backup.",
                "Intel • Rollback not verified. Check settings and backup.",
                "Intel • Reversión sin verificar. Comprueba los ajustes y el respaldo."
            )));
        }
        return Err(err);
    }
    Ok(())
}

pub(crate) fn run_intel3d(req: Request) -> Result<()> {
    if !admin::elevated() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let _lock = super::geforce::tuning_lock()?;
    let inspect = || -> Result<Backup> {
        let view = View::inspect(&Session::find(&req.adapter)?)?;
        if admin::fingerprint(&view)? != req.stamp {
            return Err(conflict());
        }
        view.plan(req.choices)
    };
    let plan = inspect()?;
    let restore = req.choices.is_none();
    let action = if restore { "Restaurar" } else { "Aplicar" };
    let mut summary = format!(
        "{action} • Intel 3D • {}\nPerfil global desta GPU. Feche jogos e editores de perfis. Os ajustes podem alterar qualidade, consumo e desempenho.\n",
        plan.adapter.label()
    );
    for c in &plan.changes {
        let target = if restore { c.before } else { c.after };
        summary.push_str(&format!("\n• {} → {}", title(c.id), target.display(c.id)));
    }
    admin::confirm(&summary)?;
    if inspect()? != plan {
        return Err(conflict());
    }
    let store = Key::create(HKEY_LOCAL_MACHINE, STORE, REG_OPTION_NON_VOLATILE)?;
    transact(&store, &plan, restore, || Session::find(&plan.adapter))
}
