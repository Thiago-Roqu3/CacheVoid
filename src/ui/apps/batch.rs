//! One reversible operation for all detected apps. The journal never supplies
//! registry paths or commands. Only the fixed rules below may be written.
use super::Product::{self, *};
use crate::{admin, library};
use serde::{Deserialize, Serialize};
use std::{io, os::windows::fs::OpenOptionsExt};

mod windows;
use windows::Windows;
#[cfg(test)]
mod tests;

const RECORD: &str = "apps-batch-v1.json";
const BRAVE: &str = r"Software\Policies\BraveSoftware\Brave";
const EDGE: &str = r"Software\Policies\Microsoft\Edge";
const CODE: &str = r"Software\Policies\Microsoft\VSCode";
const OFFICE: &str = r"Software\Policies\Microsoft\Office\Common\ClientTelemetry";
const DRIVE: &str = r"Software\Policies\Microsoft\OneDrive";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const TEAMS_TASK: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\MSTeams_8wekyb3d8bbwe\TeamsTfwStartupTask";
const SPOTIFY_TASK: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\SpotifyAB.SpotifyMusic_zpdnekdrzrea0\Spotify";

#[derive(Clone, Copy)]
enum Goal {
    Number(u32),
    Off,
    Startup,
    Task,
}

#[derive(Clone, Copy)]
struct Rule {
    app: Product,
    path: &'static str,
    name: &'static str,
    goal: Goal,
}

const fn number(app: Product, path: &'static str, name: &'static str, n: u32) -> Rule {
    Rule {
        app,
        path,
        name,
        goal: Goal::Number(n),
    }
}
const fn startup(app: Product, name: &'static str) -> Rule {
    Rule {
        app,
        path: APPROVED,
        name,
        goal: Goal::Startup,
    }
}

// Keys are stable identities across releases, independent of the order of the UI.
const RULES: &[Rule] = &[
    number(Brave, BRAVE, "BraveP3AEnabled", 0),
    number(Brave, BRAVE, "BraveStatsPingEnabled", 0),
    number(Brave, BRAVE, "BraveWebDiscoveryEnabled", 0),
    number(Brave, BRAVE, "MetricsReportingEnabled", 0),
    number(Brave, BRAVE, "UrlKeyedAnonymizedDataCollectionEnabled", 0),
    number(Brave, BRAVE, "BackgroundModeEnabled", 0),
    number(Brave, BRAVE, "HighEfficiencyModeEnabled", 1),
    number(Edge, EDGE, "DiagnosticData", 0),
    number(Edge, EDGE, "PersonalizationReportingEnabled", 0),
    number(Edge, EDGE, "UserFeedbackAllowed", 0),
    number(Edge, EDGE, "StartupBoostEnabled", 0),
    number(Edge, EDGE, "BackgroundModeEnabled", 0),
    number(Edge, EDGE, "SleepingTabsEnabled", 1),
    number(Office, OFFICE, "SendTelemetry", 3),
    Rule {
        app: Code,
        path: CODE,
        name: "TelemetryLevel",
        goal: Goal::Off,
    },
    number(Code, CODE, "EnableFeedback", 0),
    number(OneDrive, DRIVE, "DisablePauseOnBatterySaver", 0),
    number(OneDrive, DRIVE, "DisablePauseOnMeteredNetwork", 0),
    startup(Discord, "Discord"),
    startup(Spotify, "Spotify"),
    startup(Teams, "com.squirrel.Teams.Teams"),
    Rule {
        app: Teams,
        path: TEAMS_TASK,
        name: "State",
        goal: Goal::Task,
    },
    Rule {
        app: Spotify,
        path: SPOTIFY_TASK,
        name: "State",
        goal: Goal::Task,
    },
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Value {
    Missing,
    Number(u32),
    Off,
    Startup([u8; 12]),
    Other,
}

impl Rule {
    fn policy(self) -> bool {
        matches!(self.goal, Goal::Off | Goal::Number(_))
    }
    fn key(self) -> String {
        format!("{}\\{}", self.path, self.name)
    }
    fn satisfied(self, value: &Value) -> bool {
        match (self.goal, value) {
            (Goal::Number(n), Value::Number(v)) => n == *v,
            (Goal::Off, Value::Off) => true,
            (Goal::Startup, Value::Startup(b)) => matches!(&b[..4], [3 | 7, 0, 0, 0]),
            (Goal::Task, Value::Number(0 | 1 | 3)) => true,
            _ => false,
        }
    }
    // Only create absent policies. Existing user and machine policies are never overwritten.
    fn target(self, old: &Value) -> Option<Value> {
        match (self.goal, old) {
            (Goal::Number(n), Value::Missing) => Some(Value::Number(n)),
            (Goal::Off, Value::Missing) => Some(Value::Off),
            (Goal::Task, Value::Number(2)) => Some(Value::Number(1)),
            (Goal::Startup, Value::Missing | Value::Startup([2, 0, 0, 0, ..])) => {
                let mut b = [0; 12];
                b[0] = 3;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()?;
                let ticks = (now.as_nanos() / 100) as u64 + 116_444_736_000_000_000;
                b[4..].copy_from_slice(&ticks.to_le_bytes());
                Some(Value::Startup(b))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    key: String,
    old: Value,
    new: Value,
    // For Run entries, bind the approval to the exact pre-existing command without saving it.
    source: Option<String>,
}
impl Change {
    fn rule(&self) -> io::Result<Rule> {
        let rule = RULES
            .iter()
            .find(|r| r.key() == self.key)
            .copied()
            .ok_or(io::ErrorKind::InvalidData)?;
        let valid = match rule.goal {
            Goal::Startup => {
                self.source
                    .as_ref()
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|v| v.is_ascii_hexdigit()))
                    && matches!(self.old, Value::Missing | Value::Startup([2, 0, 0, 0, ..]))
                    && matches!(self.new, Value::Startup([3, 0, 0, 0, ..]))
            }
            _ => self.source.is_none() && rule.target(&self.old).as_ref() == Some(&self.new),
        };
        if !valid {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(rule)
    }

    fn desired(&self, undo: bool) -> &Value {
        if undo { &self.old } else { &self.new }
    }
}

trait Registry {
    fn installed(&self, app: Product) -> bool;
    fn read(&self, rule: Rule, machine: bool) -> io::Result<Value>;
    fn source(&self, rule: Rule) -> io::Result<Option<String>>;
    fn write(&mut self, rule: Rule, value: &Value) -> io::Result<()>;
}

// A second check immediately precedes each write, including after UAC.
fn apply_one(reg: &mut impl Registry, change: &Change, undo: bool) -> io::Result<()> {
    let rule = change.rule()?;
    let current = reg.read(rule, false)?;
    if current == *change.desired(undo) {
        return Ok(());
    }
    if current != *change.desired(!undo)
        || reg.source(rule)? != change.source
        || (!undo
            && (!reg.installed(rule.app)
                || (rule.policy() && reg.read(rule, true)? != Value::Missing)))
    {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    reg.write(rule, change.desired(undo))?;
    if reg.read(rule, false)? != *change.desired(undo) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

#[derive(Default, Clone)]
pub(super) struct Counts {
    pub detected: bool,
    pub changed: usize,
    pub ready: usize,
    pub blocked: Vec<&'static str>,
}

#[derive(Default)]
pub(super) struct Report {
    pub undo: bool,
    pub apps: [Counts; Product::LIST.len()],
    pub interrupted: bool,
}

fn load() -> io::Result<Vec<Change>> {
    let records: Vec<Change> =
        library::load_protected_optional(RECORD, 64 * 1024)?.unwrap_or_default();
    for (i, c) in records.iter().enumerate() {
        c.rule()?;
        if records[..i].iter().any(|prev| prev.key == c.key) {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(records)
}

pub(super) fn has_backup() -> bool {
    library::data(RECORD).is_ok_and(|file| file.exists())
}

fn save(changes: &[Change]) -> io::Result<()> {
    if !changes.is_empty() {
        return library::save(RECORD, &changes);
    }
    match std::fs::remove_file(library::data(RECORD)?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

enum Review {
    Skip,
    Ready,
    Pending(Change),
}
fn review(
    reg: &impl Registry,
    rule: Rule,
    prior: Option<&Change>,
    undo: bool,
) -> io::Result<Review> {
    if undo && prior.is_none() {
        return Ok(Review::Skip);
    }
    let now = reg.read(rule, false)?;
    if undo && prior.is_some_and(|c| now == c.old) {
        return Ok(Review::Ready);
    }
    if rule.policy() && !undo {
        let machine = reg.read(rule, true)?;
        if machine != Value::Missing {
            return if rule.satisfied(&machine) {
                Ok(Review::Ready)
            } else {
                Err(io::ErrorKind::PermissionDenied.into())
            };
        }
    }
    let source = reg.source(rule)?;
    if let Some(c) = prior {
        if source != c.source || (now != c.old && now != c.new) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        return Ok(if now == *c.desired(undo) {
            Review::Ready
        } else {
            Review::Pending(c.clone())
        });
    }
    if (matches!(rule.goal, Goal::Startup) && source.is_none())
        || (matches!(rule.goal, Goal::Task) && now == Value::Missing)
    {
        return Ok(Review::Skip);
    }
    if rule.satisfied(&now) {
        return Ok(Review::Ready);
    }
    let new = rule.target(&now).ok_or(io::ErrorKind::PermissionDenied)?;
    Ok(Review::Pending(Change {
        key: rule.key(),
        old: now,
        new,
        source,
    }))
}

fn run_with<R: Registry>(
    reg: &mut R,
    undo: bool,
    execute: impl FnOnce(&mut R, &[Change], bool) -> io::Result<()>,
) -> io::Result<Report> {
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(library::data("apps-batch.lock")?)?;
    let mut journal = load()?;
    let mut report = Report {
        undo,
        ..Default::default()
    };
    let mut pending = Vec::new();
    for app in Product::LIST {
        let counts = &mut report.apps[app as usize];
        counts.detected = reg.installed(app);
        if !undo && !counts.detected {
            continue;
        }
        for &rule in RULES.iter().filter(|r| r.app == app) {
            let prior = journal.iter().find(|c| c.key == rule.key());
            match review(reg, rule, prior, undo) {
                Ok(Review::Skip) => {}
                Ok(Review::Ready) => counts.ready += 1,
                Ok(Review::Pending(change)) => {
                    if prior.is_none() {
                        journal.push(change.clone());
                    }
                    pending.push(change);
                }
                Err(_) => counts.blocked.push(rule.name),
            }
        }
    }
    if !pending.is_empty() {
        // Write-ahead DPAPI journal. Preserve the first snapshot on retries.
        if !undo {
            save(&journal)?;
        }
        report.interrupted = execute(reg, &pending, undo).is_err();
        for change in &pending {
            let rule = change.rule()?;
            let counts = &mut report.apps[rule.app as usize];
            if reg
                .read(rule, false)
                .is_ok_and(|v| v == *change.desired(undo))
            {
                counts.changed += 1;
            } else {
                counts.blocked.push(rule.name);
            }
        }
    }
    // Keep only outstanding changes. Failed reads and external conflicts keep their undo data.
    journal.retain(|change| {
        !change
            .rule()
            .and_then(|rule| reg.read(rule, false))
            .is_ok_and(|v| v == change.old)
    });
    save(&journal)?;
    Ok(report)
}

fn policy_changes(changes: &[Change]) -> Vec<&Change> {
    let mut policies: Vec<_> = changes
        .iter()
        .filter(|c| c.rule().is_ok_and(|r| r.policy()))
        .collect();
    policies.sort_by(|a, b| a.key.cmp(&b.key));
    policies
}

fn execute(reg: &mut Windows, changes: &[Change], undo: bool) -> io::Result<()> {
    let policies = policy_changes(changes);
    let elevate = !policies.is_empty() && !admin::elevated() && !reg.can_set_policy();
    if elevate {
        admin::request(admin::Task::Apps(undo, admin::fingerprint(&policies)?))?;
    }
    for change in changes {
        if !elevate || !change.rule()?.policy() {
            // Each result is re-read and counted independently in the parent.
            let _ = apply_one(reg, change, undo);
        }
    }
    Ok(())
}

pub(super) fn run(undo: bool) -> io::Result<Report> {
    // Test windows must never invoke UAC or write to production policy keys.
    if cfg!(test) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    run_with(&mut Windows::default(), undo, execute)
}

fn reviewed_policies<'a>(
    reg: &impl Registry,
    journal: &'a [Change],
    undo: bool,
    expected: &str,
) -> io::Result<Vec<&'a Change>> {
    let pending: Vec<_> = policy_changes(journal)
        .into_iter()
        .filter(|c| {
            c.rule().is_ok_and(|rule| {
                (undo || reg.installed(rule.app))
                    && matches!(review(reg, rule, Some(c), undo), Ok(Review::Pending(_)))
            })
        })
        .collect();
    if pending.is_empty() || admin::fingerprint(&pending)? != expected {
        return Err(io::Error::other(
            "A lista de políticas mudou. Abra Apps e tente novamente.",
        ));
    }
    Ok(pending)
}

pub(crate) fn elevated(undo: bool, expected: &str) -> io::Result<()> {
    let mut reg = Windows::default();
    let journal = load()?;
    let pending = reviewed_policies(&reg, &journal, undo, expected)?;
    let names = pending
        .iter()
        .map(|c| c.rule().map(|r| r.app.name()))
        .collect::<io::Result<std::collections::BTreeSet<_>>>()?;
    let action = if undo { "Restaurar" } else { "Aplicar" };
    admin::confirm(&format!(
        "{action} {} políticas de privacidade e desempenho do usuário atual em {}. A execução em segundo plano, os diagnósticos e o feedback podem mudar.",
        pending.len(),
        names.into_iter().collect::<Vec<_>>().join(", ")
    ))?;
    for change in pending {
        let _ = apply_one(&mut reg, change, undo);
    }
    Ok(())
}
