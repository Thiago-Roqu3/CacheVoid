//! Device inventory and explicit, one-package Windows Update operations.
use crate::{
    amount, egui, library, localized as tr, shell,
    ui::{CARD, CYAN, IRIS, bold, button, frame, motion},
};
use serde::{Deserialize, Serialize};
use std::{io, thread::JoinHandle, time::Duration};
#[cfg(test)]
mod checks;
mod firmware;
mod rollback;
mod view;
const HISTORY: &str = "device-history.json";
const INVENTORY: &str = include_str!("drivers/inventory.ps1");
const CATALOG: &str = include_str!("drivers/catalog.ps1");
const INSTALL: &str = include_str!("drivers/install.ps1");
#[derive(Default, Deserialize)]
struct Info {
    board: String,
    vendor: String,
    revision: String,
    system: String,
    bios: String,
    date: String,
    cpu: String,
    cores: u32,
    threads: u32,
    os: String,
    bytes: u64,
    available: u64,
    modules: Vec<String>,
    compression: Option<bool>,
    chip: Vec<String>,
    devices: Vec<Device>,
    issues: Vec<String>,
}
impl Info {
    fn can_toggle(&self) -> bool {
        match self.compression {
            Some(false) => true,
            Some(true) => self.bytes > 8 * 1024 * 1024 * 1024 && self.available >= self.bytes / 5,
            None => false,
        }
    }
}
#[derive(Deserialize)]
struct Device {
    name: String,
    class: String,
    version: String,
    inf: String,
    hw: String,
    signed: bool,
}
#[derive(Clone, Deserialize, Serialize)]
struct Offer {
    id: String,
    rev: i32,
    title: String,
    class: String,
    hw: String,
    provider: String,
    size: u64,
    eula: bool,
}
impl Offer {
    fn valid(&self) -> bool {
        self.id.len() == 36
            && self.id.bytes().enumerate().all(|(i, c)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    c == b'-'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
            && self.rev > 0
            && !self.hw.is_empty()
            && !self.title.trim().is_empty()
            && matches!(
                self.class.as_str(),
                "SYSTEM"
                    | "PROCESSOR"
                    | "DISPLAY"
                    | "NET"
                    | "MEDIA"
                    | "BLUETOOTH"
                    | "USB"
                    | "HDC"
                    | "SCSIADAPTER"
            )
    }
    fn critical(&self) -> bool {
        matches!(self.class.as_str(), "HDC" | "SCSIADAPTER")
    }
}
#[derive(Clone, Deserialize, Serialize)]
struct Change {
    instance: String,
    name: String,
    old: String,
    new: String,
    ok: bool,
}
#[derive(Deserialize, Serialize, Default)]
struct Record {
    date: String,
    title: String,
    detail: String,
    items: Vec<Change>,
}
#[derive(Deserialize)]
struct Installed {
    folder: String,
    reboot: bool,
    items: Vec<Change>,
}
#[derive(Clone)]
enum Action {
    Install(Offer),
    Memory(bool),
    Rollback(Change),
    Save(firmware::Release),
}
impl Action {
    fn title(&self) -> String {
        match self {
            Self::Install(o) => o.title.clone(),
            Self::Memory(true) => tr!(
                "Desativar compactação",
                "Disable memory compression",
                "Desactivar compresión"
            ),
            Self::Memory(false) => tr!(
                "Ativar compactação",
                "Enable memory compression",
                "Activar compresión"
            ),
            Self::Rollback(c) => tr!(
                "Reverter driver de {}",
                "Roll back {}",
                "Revertir controlador de {}",
                c.name
            ),
            Self::Save(r) => format!("ASUS PRIME B550M-A · BIOS {}", r.version),
        }
    }
    fn admin(&self) -> bool {
        !matches!(self, Self::Save(_))
    }
    fn extra(&self) -> bool {
        matches!(self,Self::Install(o) if o.critical()) || matches!(self, Self::Rollback(_))
    }
    fn execute(&self) -> io::Result<(String, Vec<Change>)> {
        if self.admin() && !admin() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut changes = vec![];
        let result = match self {
            Self::Install(o) => {
                if !o.valid() || !o.eula {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                let output = shell::with_input(
                    &format!("{CATALOG}\n{INSTALL}"),
                    &serde_json::to_string(o)?,
                )?;
                let saved: Installed = serde_json::from_str(&output)?;
                changes = saved.items;
                let status = if saved.reboot {
                    restart()
                } else if changes.is_empty()
                    || changes
                        .iter()
                        .any(|d| !d.ok || d.old == d.new || d.new.is_empty())
                {
                    tr!(
                        "Confira o dispositivo e a versão no Windows.",
                        "Check the device and version in Windows.",
                        "Verifica dispositivo y versión en Windows."
                    )
                } else {
                    tr!(
                        "Driver verificado.",
                        "Driver verified.",
                        "Controlador verificado."
                    )
                };
                format!("{status}  ·  Backup: {}", saved.folder)
            }
            Self::Memory(old) => {
                let out = shell::with_input(
                    include_str!("drivers/memory.ps1"),
                    &serde_json::json!({"old":old}).to_string(),
                )?;
                if serde_json::from_str::<bool>(&out)? == *old {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                tr!(
                    "Estado verificado. Para desfazer, use a ação inversa em Hardware.",
                    "Verified. Use the opposite action under Hardware to undo.",
                    "Verificado. Invierte el cambio en Hardware."
                )
            }
            Self::Rollback(c) => {
                if rollback::rollback(c)? {
                    restart()
                } else {
                    tr!(
                        "Reversão solicitada. Confira a versão instalada.",
                        "Rollback requested. Check installed version.",
                        "Reversión solicitada. Revisa la versión."
                    )
                }
            }
            Self::Save(r) => r.save()?,
        };
        Ok((result, changes))
    }
}
fn restart() -> String {
    tr!(
        "Reinicie o Windows para concluir.",
        "Restart Windows to finish.",
        "Reinicia Windows para terminar."
    )
}
fn admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}
fn inventory() -> io::Result<Info> {
    Ok(serde_json::from_str(&shell::run(INVENTORY)?)?)
}
fn offers() -> io::Result<Vec<Offer>> {
    let all: Vec<Offer> = serde_json::from_str(&shell::run(CATALOG)?)?;
    Ok(all.into_iter().filter(Offer::valid).collect())
}
fn perform(action: Action) -> io::Result<String> {
    let mut history = library::load::<Vec<Record>>(HISTORY)?;
    let date = crate::overview::now();
    history.truncate(99);
    history.insert(
        0,
        Record {
            date,
            title: action.title(),
            detail: tr!(
                "Iniciado. Confira o resultado no Windows.",
                "Started. Verify in Windows.",
                "Iniciado. Verifica en Windows."
            ),
            items: vec![],
        },
    );
    library::save(HISTORY, &history)?;
    let result = action.execute();
    match &result {
        Ok((msg, items)) => {
            history[0].detail = msg.clone();
            history[0].items = items.clone();
        }
        Err(err) => history[0].detail = format!("⚠ {}", short(err)),
    }
    library::save(HISTORY, &history)?;
    result.map(|(s, _)| s)
}
fn short(e: &io::Error) -> String {
    e.to_string()
        .lines()
        .take(2)
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(390)
        .collect()
}
enum Output {
    Read(Box<Info>),
    Catalog(Vec<Offer>),
    Bios(firmware::Release),
    Done(String),
}
#[derive(Default)]
pub(crate) struct Panel {
    tab: usize,
    attempted: bool,
    info: Option<Info>,
    offers: Option<Vec<Offer>>,
    bios: Option<firmware::Release>,
    job: Option<JoinHandle<io::Result<Output>>>,
    log: Vec<Record>,
    review: Option<Action>,
    confirm: bool,
    message: String,
    fail: bool,
    filter: String,
    channel: usize,
    working: bool,
    log_failed: bool,
}
impl Panel {
    fn start(&mut self, job: impl FnOnce() -> io::Result<Output> + Send + 'static) {
        if self.job.is_none() {
            self.message.clear();
            self.fail = false;
            self.job = Some(std::thread::spawn(job));
        }
    }
    fn refresh(&mut self) {
        self.attempted = true;
        let log = library::load(HISTORY);
        self.log_failed = log.is_err();
        self.log = log.unwrap_or_default();
        self.start(|| inventory().map(Box::new).map(Output::Read));
    }
    fn poll(&mut self, ui: &egui::Ui) {
        if !self.attempted {
            self.refresh();
        }
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            let result = self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("TR Tweaks")));
            if self.working {
                self.working = false;
                self.info = None;
                self.offers = None;
                self.bios = None;
                self.refresh();
            }
            match result {
                Ok(Output::Read(d)) => self.info = Some(*d),
                Ok(Output::Catalog(o)) => self.offers = Some(o),
                Ok(Output::Bios(r)) => self.bios = Some(r),
                Ok(Output::Done(s)) => self.message = s,
                Err(e) => {
                    self.fail = true;
                    self.message = short(&e);
                }
            }
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy() {
        let mut d = Info {
            bytes: 8 << 30,
            available: 4 << 30,
            compression: Some(true),
            ..Default::default()
        };
        assert!(!d.can_toggle());
        d.bytes = 16 << 30;
        assert!(d.can_toggle());
        d.available = 1 << 30;
        assert!(!d.can_toggle());
        d.compression = Some(false);
        assert!(d.can_toggle());
        let mut o = Offer {
            id: "12345678-1234-1234-1234-123456789abc".into(),
            class: "SCSIADAPTER".into(),
            hw: "PCI".into(),
            title: "SSD".into(),
            provider: "test".into(),
            size: 1,
            rev: 1,
            eula: true,
        };
        assert!(o.valid() && Action::Install(o.clone()).extra());
        o.class = "FIRMWARE".into();
        assert!(!o.valid());
        o.class = "NET".into();
        o.id.replace_range(0..1, "'");
        assert!(!o.valid());
    }
    #[test]
    #[ignore = "Read-only Windows Update and inventory"]
    fn local() {
        let i = inventory().unwrap();
        assert!(!i.board.is_empty());
        println!(
            "{} devices, {} eligible offers",
            i.devices.len(),
            offers().unwrap().len()
        );
    }
}
