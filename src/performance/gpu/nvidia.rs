//! NVIDIA settings are shared driver profiles, not per-adapter clocks.
mod catalog;
mod drs;
mod panel;
use super::registry::{Key, Value, check, conflict};
use crate::{admin, localized as tr};
use catalog::{COUNT, PROFILES, items};
use drs::Session;
pub(super) use panel::Panel;
use serde::{Deserialize, Serialize};
use std::io::{Error, ErrorKind, Result};
use windows_sys::Win32::System::Registry::*;

const STORE: &str = r"SOFTWARE\TR Tweaks\NVIDIA\DRS";
fn profile(index: u8) -> Result<&'static str> {
    PROFILES
        .get(index as usize)
        .copied()
        .ok_or_else(|| ErrorKind::InvalidInput.into())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum State {
    Inherited(Option<u32>),
    Factory(u32),
    User(u32),
}
impl State {
    fn effective(self) -> Option<u32> {
        match self {
            Self::Inherited(n) => n,
            Self::Factory(n) | Self::User(n) => Some(n),
        }
    }
    fn matches(self, expected: Self) -> bool {
        // Removing an override must follow the current parent, even if
        // its effective value changed since backup.
        self == expected || matches!((self, expected), (Self::Inherited(_), Self::Inherited(_)))
    }
}
trait Driver {
    fn read(&self, id: u32) -> Result<State>;
    fn stage(&mut self, id: u32, state: State) -> Result<()>;
    fn save(&mut self) -> Result<()>;
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: u32,
    before: State,
    after: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    profile: u8,
    version: u32,
    entries: Vec<Entry>,
}
impl Backup {
    fn decode(raw: &Value, index: u8, version: u32) -> Result<Self> {
        if raw.kind != REG_BINARY {
            return Err(conflict());
        }
        let b: Self = serde_json::from_slice(&raw.data)?;
        if b.profile != index || b.version != version {
            return Err(Error::other(tr!(
                "O backup pertence a outro perfil ou versão do driver. Backup preservado.",
                "Backup belongs to another profile or driver version. Backup retained.",
                "El respaldo pertenece a otro perfil o versión del controlador. Se conserva el respaldo."
            )));
        }
        let catalog = items();
        if !(1..=COUNT).contains(&b.entries.len())
            || b.entries.iter().enumerate().any(|(i, e)| {
                b.entries[..i].iter().any(|p| p.id == e.id)
                    || e.before.effective() == Some(e.after)
                    || !catalog.iter().any(|item| {
                        item.applies(index) && item.id == e.id && item.options.contains(&e.after)
                    })
            })
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(b)
    }
    fn encode(&self) -> Result<Value> {
        Ok(Value {
            kind: REG_BINARY,
            data: serde_json::to_vec(self)?,
        })
    }
}
type Choices = [Option<u32>; COUNT];
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    index: u8,
    choices: Option<Choices>,
    stamp: String,
}

#[derive(Serialize)]
struct Row {
    current: State,
    options: Vec<u32>,
}
#[derive(Serialize)]
struct View {
    index: u8,
    gpu: String,
    version: u32,
    rows: Vec<Option<Row>>,
    backup: Option<Backup>,
}
// A new driver must not consume or overwrite an older driver's backup.
fn backup_key(index: u8, version: u32) -> Result<String> {
    Ok(format!("{}-{version}", profile(index)?))
}
fn stored(name: &str) -> Result<Option<Value>> {
    match Key::open(HKEY_LOCAL_MACHINE, STORE, KEY_QUERY_VALUE) {
        Ok(k) => k.get(name),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
impl View {
    fn shader_cache(&self) -> Choices {
        let catalog = items();
        std::array::from_fn(|i| {
            let row = self.rows[i].as_ref()?;
            let current = row.current.effective()?;
            let target = match (catalog[i].id, current) {
                (0x00198fff, 0) => 1,
                // Preserve custom finite limits and inherited per-game settings.
                (catalog::CACHE, u32::MAX) if self.index == 0 => catalog::CACHE_DEFAULT,
                _ => return None,
            };
            row.options.contains(&target).then_some(target)
        })
    }
    fn reduce_filters(&self) -> Choices {
        let catalog = items();
        std::array::from_fn(|i| {
            let row = self.rows[i].as_ref()?;
            let current = row.current.effective()?;
            // Only remove known user or inherited overrides in named profiles.
            if self.index == 0
                || matches!(row.current, State::Factory(_))
                || !row.options.contains(&0)
            {
                return None;
            }
            match (catalog[i].id, current) {
                (0x10d2bb16, 1) | (0x10d48a85, 8) | (0x1074c972, 1) => Some(0),
                _ => None,
            }
        })
    }
    fn preset(&self, p: super::presets::Preset) -> Choices {
        let catalog = items();
        std::array::from_fn(|i| {
            let row = self.rows[i].as_ref()?;
            let target = p.pick(match catalog[i].id {
                0x00ce2691 => [20, 0, 0xfffffff6],
                0x0084cd70 | 0x00e73211 => [1, 0, 0],
                0x0019bb68 => [0, 0, 1],
                0x00198fff => [1, 1, 1],
                _ => return None,
            })?;
            (row.options.contains(&target) && row.current.effective() != Some(target))
                .then_some(target)
        })
    }
    fn inspect(index: u8, session: &Session) -> Result<Self> {
        let backup = stored(&backup_key(index, session.version)?)?
            .as_ref()
            .map(|v| Backup::decode(v, index, session.version))
            .transpose()?;
        let rows = items()
            .iter()
            .map(|item| {
                // Settings unsupported by the installed driver are never selectable.
                if !item.applies(index) {
                    return None;
                }
                let available = session.available(item.id).ok()?;
                let options: Vec<_> = item
                    .options
                    .iter()
                    .copied()
                    .filter(|&n| item.supports(n, &available))
                    .collect();
                if options.is_empty() {
                    return None;
                }
                Some(Row {
                    current: session.read(item.id).ok()?,
                    options,
                })
            })
            .collect();
        Ok(Self {
            index,
            gpu: session.gpu.clone(),
            version: session.version,
            rows,
            backup,
        })
    }
    fn plan(&self, choices: Option<Choices>) -> Result<Backup> {
        let Some(choices) = choices else {
            return self.backup.clone().ok_or_else(conflict);
        };
        if self.backup.is_some() {
            return Err(conflict());
        }
        let mut entries = Vec::new();
        for ((item, row), chosen) in items().iter().zip(&self.rows).zip(choices) {
            let Some(after) = chosen else { continue };
            let row = row
                .as_ref()
                .filter(|r| r.options.contains(&after))
                .ok_or_else(conflict)?;
            if row.current.effective() != Some(after) {
                entries.push(Entry {
                    id: item.id,
                    before: row.current,
                    after,
                });
            }
        }
        if entries.is_empty() {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(Backup {
            profile: self.index,
            version: self.version,
            entries,
        })
    }
}

fn verify(driver: &impl Driver, b: &Backup, restore: bool) -> Result<()> {
    for e in &b.entries {
        let expected = if restore {
            e.before
        } else {
            State::User(e.after)
        };
        if !driver.read(e.id)?.matches(expected) {
            return Err(conflict());
        }
    }
    Ok(())
}
// Stage in memory first. A conflict or a rejected value discards the entire
// session before SaveSettings. Restore can resume after partial persistence.
fn stage(driver: &mut impl Driver, b: &Backup, restore: bool) -> Result<bool> {
    let mut changed = false;
    for e in &b.entries {
        let current = driver.read(e.id)?;
        let applied = State::User(e.after);
        let target = if restore {
            if current.matches(e.before) {
                continue;
            }
            if current != applied {
                return Err(conflict());
            }
            e.before
        } else {
            if current != e.before {
                return Err(conflict());
            }
            applied
        };
        driver.stage(e.id, target)?;
        changed = true;
    }
    verify(driver, b, restore)?;
    Ok(changed)
}

fn transact<D: Driver>(
    driver: &mut D,
    store: &Key,
    b: &Backup,
    restore: bool,
    mut reload: impl FnMut() -> Result<D>,
) -> Result<()> {
    let name = &backup_key(b.profile, b.version)?;
    let raw = b.encode()?;
    let expected = restore.then_some(&raw);
    if store.get(name)?.as_ref() != expected {
        return Err(conflict());
    }
    let dirty = stage(driver, b, restore)?;
    if !restore {
        store.replace(name, None, Some(&raw))?;
        if let Err(err) = check(unsafe { RegFlushKey(store.0) }) {
            // SaveSettings has not run. Only discard our own unused record.
            store.replace(name, Some(&raw), None)?;
            return Err(err);
        }
    }
    let result = (|| {
        if dirty {
            driver.save()?;
        }
        verify(&reload()?, b, restore)?;
        if store.get(name)?.as_ref() != Some(&raw) {
            return Err(conflict());
        }
        Ok(())
    })();
    if result.is_ok() && restore {
        store.replace(name, Some(&raw), None)?;
    }
    if result.is_err() && !restore {
        // SaveSettings can fail after changing a subset. Never overwrite
        // unrelated settings or a value changed by another controller.
        let recovery = (|| -> Result<()> {
            match store.get(name)? {
                None => {
                    // Reinstate a lost recovery record before retrying, but
                    // never overwrite another controller's replacement.
                    store.replace(name, None, Some(&raw))?;
                    check(unsafe { RegFlushKey(store.0) })?;
                }
                Some(saved) if saved != raw => return Err(conflict()),
                Some(_) => {}
            }
            let mut fresh = reload()?;
            if stage(&mut fresh, b, true)? {
                fresh.save()?;
            }
            verify(&reload()?, b, true)?;
            store.replace(name, Some(&raw), None)
        })();
        if recovery.is_err() {
            return Err(Error::other(tr!(
                "NVAPI • Não foi possível confirmar a reversão. Confira o perfil e o backup antes de tentar novamente.",
                "NVAPI • Rollback could not be verified. Check the profile and backup before retrying.",
                "NVAPI • No se pudo verificar la reversión. Comprueba el perfil y el respaldo antes de reintentar."
            )));
        }
    }
    result
}
pub(crate) fn run_nvidia(req: Request) -> Result<()> {
    if !admin::elevated() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let name = profile(req.index)?;
    let _lock = super::geforce::tuning_lock()?;
    let view = View::inspect(req.index, &Session::open(req.index)?)?;
    if req.stamp != admin::fingerprint(&view)? {
        return Err(conflict());
    }
    let plan = view.plan(req.choices)?;
    let restore = req.choices.is_none();
    let mut summary = String::new();
    for item in items() {
        if let Some(e) = plan.entries.iter().find(|e| e.id == item.id) {
            let target = if !restore {
                item.display(e.after)
            } else {
                match e.before {
                    State::Inherited(_) => "Herdado".into(),
                    State::Factory(_) => "Padrão NVIDIA".into(),
                    State::User(n) => item.display(n),
                }
            };
            summary.push_str(&format!("\n• {} → {target}", item.label));
        }
    }
    let action = if restore { "Restaurar" } else { "Aplicar" };
    admin::confirm(&format!(
        "{action} • NVIDIA • {name}\n{}\n{summary}\n\nO perfil base afeta todos os aplicativos que herdam esses ajustes. As mudanças persistem e podem afetar qualidade, consumo e espaço em disco. Feche jogos e outros editores de perfis.",
        view.gpu
    ))?;
    execute_confirmed(&req, &plan)
}

fn execute_confirmed(req: &Request, plan: &Backup) -> Result<()> {
    let restore = req.choices.is_none();
    // Enumeration alone cannot guarantee writability. Prove both directions
    // in a disposable session before creating any persistent backup.
    if !restore {
        let mut trial = Session::open(req.index)?;
        if trial.version != plan.version {
            return Err(conflict());
        }
        stage(&mut trial, plan, false)?;
        stage(&mut trial, plan, true)?;
    }
    let mut session = Session::open(req.index)?;
    if req.stamp != admin::fingerprint(&View::inspect(req.index, &session)?)? {
        return Err(conflict());
    }
    let store = Key::create(HKEY_LOCAL_MACHINE, STORE, REG_OPTION_NON_VOLATILE)?;
    transact(&mut session, &store, plan, restore, || {
        let fresh = Session::open(req.index)?;
        if fresh.version != plan.version {
            return Err(conflict());
        }
        Ok(fresh)
    })
}
#[cfg(test)]
mod tests;
