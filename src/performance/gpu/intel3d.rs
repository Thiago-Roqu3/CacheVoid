//! Global Intel 3D settings. IGCL commits each setter immediately.
mod catalog;
mod native;
mod panel;
#[cfg(test)]
mod tests;
use super::integrated::Profile;
use super::registry::{Key, Value, conflict};
use crate::diagnostics::energy::profile::adaptive::Mode;
use crate::{admin, localized as tr};
use catalog::*;
use native::Session;

pub(super) fn integrated(mode: Mode, ac: bool) -> Result<Vec<Profile>> {
    panel::scan()?
        .iter()
        .filter(|v| v.adapter.integrated)
        .map(|v| v.automatic(mode, ac))
        .collect()
}
impl View {
    fn low_latency(&self) -> Option<Choices> {
        let mut choices = [None; COUNT];
        let i = IDS.iter().position(|&id| id == 16)?;
        if self.rows[i]?.current.number != 0 {
            return None;
        }
        choices[i] = Some(Setting::on(1));
        self.plan(Some(choices)).ok().map(|_| choices)
    }
    fn automatic(&self, mode: Mode, ac: bool) -> Result<Profile> {
        if !self.adapter.integrated {
            return Err(conflict());
        }
        let undo = self.backup.is_some();
        let mut out = [None; COUNT];
        if !undo {
            for (i, id) in IDS.into_iter().enumerate() {
                let Some(row) = self.rows[i] else { continue };
                let target = match id {
                    5 => Setting::on(i32::from(mode == Mode::Balanced)),
                    3 | 4 if row.current.number != 0 => Setting::on(0),
                    8 if row.current.number > 1 => Setting::on(0),
                    7 if row.current.enabled == 1 && mode != Mode::Balanced => Setting {
                        enabled: 0,
                        ..row.current
                    },
                    16 if mode == Mode::Performance && ac && row.current.number == 0 => {
                        Setting::on(1)
                    }
                    _ => continue,
                };
                out[i] = Some(target);
                if self.plan(Some(out)).is_err() {
                    out[i] = None;
                }
            }
        }
        let choices = (!undo).then_some(out);
        let mut details = vec![];
        let request = if undo || out.iter().any(Option::is_some) {
            let plan = self.plan(choices)?;
            for c in &plan.changes {
                let i = IDS.iter().position(|id| *id == c.id).ok_or_else(conflict)?;
                let current = self.rows[i].ok_or_else(conflict)?.current;
                let target = if undo { c.before } else { c.after };
                details.push(format!(
                    "{}   ·   {} → {}",
                    title(c.id),
                    current.display(c.id),
                    target.display(c.id)
                ));
            }
            Some(admin::Task::Intel3d(Request {
                adapter: self.adapter.clone(),
                stamp: admin::fingerprint(self)?,
                choices,
            }))
        } else {
            None
        };
        Ok(Profile {
            label: self.adapter.label(),
            details,
            undo,
            request,
        })
    }
}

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
#[cfg(test)]
use super::transaction::verify;
use super::transaction::{Change, Driver};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    adapter: Adapter,
    changes: Vec<Change<Setting>>,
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
    #[serde(skip)]
    rebar: Option<bool>,
    rows: Rows,
    backup: Option<Backup>,
}
impl View {
    fn reduced_load(&self) -> Choices {
        let mut out = [None; COUNT];
        for (i, id) in IDS.into_iter().enumerate() {
            let Some(row) = self.rows[i] else { continue };
            let target = match id {
                3..=5 => Setting::on(0),
                8 if row.current.number > 1 => Setting::on(0),
                7 if row.current.enabled == 1 => Setting {
                    enabled: 0,
                    ..row.current
                },
                _ => continue,
            };
            out[i] = Some(target);
            if self.plan(Some(out)).is_err() {
                out[i] = None;
            }
        }
        out
    }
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
            rebar: (!d.adapter.integrated).then(|| d.rebar()).flatten(),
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

fn transact<D: Driver<Setting>>(
    store: &Key,
    b: &Backup,
    restore: bool,
    open: impl FnMut() -> Result<D>,
) -> Result<()> {
    super::transaction::transact(
        store,
        &b.adapter.key(),
        b.encode()?,
        &b.changes,
        restore,
        open,
    )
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
