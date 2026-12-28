//! Reversible Windows CPU policies. Only changed indices are owned by a profile.
use super::*;
use crate::{library, localized as tr};
use serde::{Deserialize, Serialize};

const STORE: &str = "cpu-adaptive-v1.json";
const AUTONOMOUS: GUID = GUID::from_u128(0x8baa4a8a_14c6_4451_8e8b_14bdbd197537);
const LONG: GUID = GUID::from_u128(0x93b8b6dc_0698_4d1c_9ee4_0644e900c85d);
const SHORT: GUID = GUID::from_u128(0xbae08b81_2d5e_4688_ad6a_13243356654b);

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub(crate) enum Mode {
    #[default]
    Auto,
    Performance,
    Balanced,
    Efficiency,
}
impl Mode {
    pub fn name(self) -> String {
        match self {
            Self::Auto => tr!("Automático", "Automatic", "Automático"),
            Self::Performance => tr!("Desempenho", "Performance", "Rendimiento"),
            Self::Balanced => tr!("Equilibrado", "Balanced", "Equilibrado"),
            Self::Efficiency => tr!("Eficiência", "Efficiency", "Eficiencia"),
        }
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hardware {
    pub supported: bool,
    pub mobile: bool,
    pub hybrid: bool,
    pub uma: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Key {
    Min,
    Max,
    Epp,
    Min1,
    Epp1,
    Schedule,
    Brief,
}
use Key::*;
impl Key {
    fn spec(self) -> (GUID, &'static str) {
        match self {
            Min => (MINIMUM, "PROCTHROTTLEMIN"),
            Max => (MAXIMUM, "PROCTHROTTLEMAX"),
            Epp => (ENERGY_PREFERENCE, "PERFEPP"),
            Min1 => (CLASS1_MINIMUM, "PROCTHROTTLEMIN1"),
            Epp1 => (CLASS1_PREFERENCE, "PERFEPP1"),
            Schedule => (LONG, "SCHEDPOLICY"),
            Brief => (SHORT, "SHORTSCHEDPOLICY"),
        }
    }
    fn target(self, h: Hardware, mode: Mode, battery: bool, old: u32) -> Option<u32> {
        if !h.supported
            || old > 100
            || (battery && !h.mobile)
            || (matches!(self, Min1 | Epp1 | Schedule | Brief) && !h.hybrid)
        {
            return None;
        }
        let next = match self {
            // Never raise a lower floor or an OEM battery limit.
            Min | Min1 => old.min(5),
            Max if !battery && mode == Mode::Performance && old > 0 => 100,
            Max => return None,
            Epp | Epp1 if battery => old.max(if mode == Mode::Efficiency { 80 } else { 65 }),
            Epp | Epp1 => match mode {
                Mode::Auto if h.mobile || h.uma => 25,
                Mode::Auto => old.min(15),
                Mode::Performance => {
                    if h.uma {
                        10
                    } else {
                        0
                    }
                }
                Mode::Balanced => 35,
                Mode::Efficiency => old.max(60),
            },
            // Remove hard affinity restrictions only. Leave preference policies alone.
            Schedule | Brief if !battery && matches!(old, 1 | 3) => 5,
            Schedule | Brief => return None,
        };
        (old != next).then_some(next)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delta {
    key: Key,
    battery: bool,
    before: u32,
    after: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    plan: String,
    hw: Hardware,
    mode: Mode,
    changes: Vec<Delta>,
}

fn conflict() -> io::Error {
    io::Error::other(tr!(
        "O plano mudou. Atualize e confira os valores.",
        "Plan changed. Refresh and check the values.",
        "El plan cambió. Actualiza y revisa los valores."
    ))
}
fn load() -> io::Result<Option<Backup>> {
    library::load_protected_optional(STORE, 4096)
}

trait Plan {
    fn id(&self) -> io::Result<String>;
    fn get(&self, key: GUID, dc: bool) -> io::Result<Option<u32>>;
    fn set(&self, change: Delta, value: u32) -> io::Result<()>;
    fn activate(&self) -> io::Result<()>;
    fn value(&self, d: Delta) -> io::Result<u32> {
        self.get(d.key.spec().0, d.battery)?.ok_or_else(conflict)
    }
}
struct Windows(GUID);
impl Windows {
    fn open() -> io::Result<Self> {
        allocated_guid(|out| unsafe { PowerGetActiveScheme(null_mut(), out) }).map(Self)
    }
}
impl Plan for Windows {
    fn id(&self) -> io::Result<String> {
        let id = id_text(&self.0);
        if active_id()? != id {
            return Err(conflict());
        }
        Ok(id)
    }
    fn get(&self, key: GUID, dc: bool) -> io::Result<Option<u32>> {
        let mut n = 0;
        let read = if dc {
            PowerReadDCValueIndex
        } else {
            PowerReadACValueIndex
        };
        let status = unsafe { read(null_mut(), &self.0, &PROCESSOR, &key, &mut n) };
        if matches!(status, 2 | 50 | 1168) {
            return Ok(None);
        }
        check(status)?;
        Ok(Some(n))
    }
    fn set(&self, d: Delta, value: u32) -> io::Result<()> {
        self.id()?;
        let write = if d.battery {
            PowerWriteDCValueIndex
        } else {
            PowerWriteACValueIndex
        };
        check(unsafe { write(null_mut(), &self.0, &PROCESSOR, &d.key.spec().0, value) })
    }
    fn activate(&self) -> io::Result<()> {
        self.id()?;
        check(unsafe { PowerSetActiveScheme(null_mut(), &self.0) })
    }
}

impl Backup {
    fn build(p: &impl Plan, hw: Hardware, mode: Mode, independent_max: bool) -> io::Result<Self> {
        let mut b = Self {
            plan: p.id()?,
            hw,
            mode,
            changes: vec![],
        };
        if !hw.supported {
            return Err(io::ErrorKind::Unsupported.into());
        }
        for dc in [false, true] {
            if dc && !hw.mobile {
                continue;
            }
            let autonomous = p.get(AUTONOMOUS, dc)? == Some(1);
            for key in [Min, Max, Epp, Min1, Epp1, Schedule, Brief] {
                if (key == Max && independent_max)
                    || (matches!(key, Epp | Epp1) && !autonomous)
                    || (!hw.hybrid && matches!(key, Min1 | Epp1 | Schedule | Brief))
                {
                    continue;
                }
                if let Some(before) = p.get(key.spec().0, dc)?
                    && let Some(after) = key.target(hw, mode, dc, before)
                {
                    b.changes.push(Delta {
                        key,
                        battery: dc,
                        before,
                        after,
                    });
                }
            }
        }
        Ok(b)
    }
    fn validate(&self, p: &impl Plan) -> io::Result<Vec<u32>> {
        if self.plan != p.id()? {
            let id = &self.plan;
            return Err(io::Error::other(tr!(
                "Backup de outro plano. Reative {id} para restaurar.",
                "Another plan has a backup. Reactivate {id} to restore.",
                "Otro plan tiene una copia. Reactiva {id} para restaurar."
            )));
        }
        self.changes
            .iter()
            .enumerate()
            .map(|(i, &d)| {
                if d.key.target(self.hw, self.mode, d.battery, d.before) != Some(d.after)
                    || self.changes[..i]
                        .iter()
                        .any(|x| x.key == d.key && x.battery == d.battery)
                {
                    return Err(conflict());
                }
                let now = p.value(d)?;
                if now != d.before && now != d.after {
                    let name = d.key.spec().1;
                    let from = d.before;
                    let to = d.after;
                    return Err(io::Error::other(format!(
                        "{} · {name} = {now} ({from} → {to})",
                        conflict()
                    )));
                }
                Ok(now)
            })
            .collect()
    }
    fn apply(
        &self,
        p: &impl Plan,
        seen: &[u32],
        undo: bool,
        attempted: &mut usize,
    ) -> io::Result<()> {
        if self.changes.is_empty() || self.validate(p)? != seen {
            return Err(conflict());
        }
        let desired = |d: Delta| if undo { d.before } else { d.after };
        for (i, &d) in self.changes.iter().enumerate() {
            let value = desired(d);
            if p.value(d)? != seen[i] {
                return Err(conflict());
            }
            if seen[i] != value {
                let peer = match d.key {
                    Min => Some((MAXIMUM, true)),
                    Max => Some((MINIMUM, false)),
                    Min1 => Some((CLASS1_MAXIMUM, true)),
                    _ => None,
                };
                if let Some((key, is_min)) = peer
                    && let Some(other) = p.get(key, d.battery)?
                    && (if is_min { value > other } else { value < other })
                {
                    return Err(conflict());
                }
                *attempted = i + 1;
                p.set(d, value)?;
            }
            if p.value(d)? != value {
                return Err(conflict());
            }
        }
        p.activate()?;
        if self
            .validate(p)?
            .iter()
            .zip(&self.changes)
            .any(|(&v, &d)| v != desired(d))
        {
            return Err(conflict());
        }
        Ok(())
    }
    fn rollback(&self, p: &impl Plan, attempted: usize) -> io::Result<()> {
        let now = self.validate(p)?;
        // Never undo another tool's write to a setting we didn't attempt.
        if self
            .changes
            .iter()
            .zip(&now)
            .skip(attempted)
            .any(|(d, &v)| v != d.before)
        {
            return Err(conflict());
        }
        if attempted == 0 {
            return Ok(());
        }
        self.apply(p, &now, true, &mut 0)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Preview {
    backup: Backup,
    seen: Vec<u32>,
    pub undo: bool,
}
impl Preview {
    pub fn read(hw: Hardware, mode: Mode) -> io::Result<Self> {
        let p = Windows::open()?;
        let saved = load()?;
        let undo = saved.is_some();
        let backup = match saved {
            Some(b) if !b.changes.is_empty() => b,
            Some(_) => return Err(conflict()),
            None => {
                let name = format!("ac-{}-PROCTHROTTLEMAX.json", p.id()?);
                Backup::build(&p, hw, mode, library::data(&name)?.try_exists()?)?
            }
        };
        let seen = backup.validate(&p)?;
        Ok(Self { backup, seen, undo })
    }
    pub fn mode(&self) -> Mode {
        self.backup.mode
    }
    pub fn lines(&self) -> Vec<String> {
        self.backup
            .changes
            .iter()
            .zip(&self.seen)
            .map(|(d, now)| {
                let src = if d.battery { "DC" } else { "AC" };
                let label = d.key.spec().1;
                let next = if self.undo { d.before } else { d.after };
                format!("{src}   ·   {label}   {now} → {next}")
            })
            .collect()
    }
    pub fn commit(&self) -> io::Result<()> {
        let _guard = super::super::power_lock()?;
        let b = &self.backup;
        if b.changes.is_empty() || Self::read(b.hw, b.mode)? != *self {
            return Err(conflict());
        }
        let p = Windows::open()?;
        if !self.undo {
            library::save(STORE, b)?;
        }
        if load()?.as_ref() != Some(b) {
            return Err(conflict());
        }
        let mut attempted = 0;
        if let Err(e) = b.apply(&p, &self.seen, self.undo, &mut attempted) {
            // A partial restore remains retryable. On apply failure, restore only
            // when the complete set still matches known old/new values.
            if !self.undo && b.rollback(&p, attempted).is_ok() {
                remove(b)?;
                return Err(io::Error::other(format!(
                    "{e} · {}",
                    tr!(
                        "Valores restaurados.",
                        "Values restored.",
                        "Valores restaurados."
                    )
                )));
            }
            return Err(io::Error::other(format!(
                "{e} · {}",
                tr!(
                    "Backup preservado.",
                    "Backup retained.",
                    "Copia conservada."
                )
            )));
        }
        if self.undo {
            remove(b)?;
        }
        Ok(())
    }
}
fn remove(expected: &Backup) -> io::Result<()> {
    if load()?.as_ref() != Some(expected) {
        return Err(conflict());
    }
    std::fs::remove_file(library::data(STORE)?)
}

#[cfg(test)]
mod tests;
