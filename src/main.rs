#![windows_subsystem = "windows"]
mod admin;
mod cache;
mod diagnostics;
mod dns;
mod drivers;
mod health;
mod installation;
mod internet;
mod l10n;
mod library;
mod locks;
mod overview;
mod performance;
mod preferences;
mod protection;
mod shell;
mod startup;
mod tools;
mod tray;
mod ui;
mod updates;
const APP_NAME: &str = "TR Tweaks";
const RELEASE_REPO: &str = "Thiago-Roqu3/TR-Tweaks";
use eframe::egui::{self, Color32 as C, RichText as T};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

#[derive(Default, Clone, PartialEq, Hash, Debug)]
enum Scope {
    Temp,
    Quick,
    #[default]
    Home,
    Browser,
    Dev,
    Disk(PathBuf),
}
#[derive(Default)]
struct App {
    rows: Vec<(cache::Entry, bool)>,
    scope: Scope,
    prefs: library::Prefs,
    center: tools::Center,
    navigation: ui::Navigation,
    protected_error: bool,
    acknowledge: bool,
    hidden_ack: bool,
    include_manual: bool,
    quick: bool,
    health: health::Panel,
    overview: overview::Overview,
    ide_path: String,
    custom: bool,
    editing_ide: bool,
    logo: Option<egui::TextureHandle>,
    started: Option<std::time::Instant>,
    search_keys: Vec<String>,
    disks: Vec<PathBuf>,
    free: Vec<String>,
    job: Option<JoinHandle<std::io::Result<cache::Report>>>,
    stop: Arc<AtomicBool>,
    cleaning: bool,
    status: String,
    errors: Vec<String>,
    confirm: bool,
    filter: String,
    kind: Option<cache::Kind>,
}
impl App {
    fn start(&mut self, entries: Vec<cache::Entry>) {
        if !entries.is_empty()
            && (!self.confirm
                || !self.acknowledge
                || !entries.iter().eq(self
                    .rows
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(entry, _)| entry))
                || (!self.hidden_ack && self.hidden_count() > 0)
                || self.protected_error
                || self.job.is_some())
        {
            return;
        }
        self.started = Some(std::time::Instant::now());
        self.search_keys.clear();
        self.confirm = false;
        self.acknowledge = false;
        self.hidden_ack = false;
        self.include_manual = false;
        self.center.page = tools::Page::None;
        self.cleaning = !entries.is_empty();
        self.errors.clear();
        self.filter.clear();
        self.kind = None;
        self.stop.store(false, Ordering::Relaxed);
        let stop = self.stop.clone();
        self.disks = cache::disks().unwrap_or_default();
        self.free = self
            .disks
            .iter()
            .map(|p| cache::free_space(p).map(amount).unwrap_or_default())
            .collect();
        if self.scope == Scope::Quick {
            self.quick = true;
            self.scope = Scope::Home;
        }
        let scope = self.scope.clone();
        let prefs = self.prefs.clone();
        let custom = (scope == Scope::Dev && self.custom)
            .then(|| PathBuf::from(self.ide_path.trim().trim_matches('"')));
        if scope == Scope::Home {
            self.overview.available = 0;
            self.overview.candidates.clear();
            self.overview.apps.clear();
        }
        self.overview.refresh(&self.disks);
        let drive = self.overview.selected().cloned();
        self.rows.clear();
        self.status = if self.cleaning {
            crate::l10n::t("Excluindo e verificando…")
        } else {
            crate::l10n::t("Analisando…")
        }
        .into();
        self.job = Some(thread::spawn(move || {
            if !entries.is_empty() {
                let _settings = prefs.lock_current()?;
                return cache::clean_with(&entries, &prefs);
            }
            match scope {
                Scope::Temp => cache::app_files(&stop),
                Scope::Dev if custom.is_some() => cache::ide::custom(&custom.unwrap(), &stop),
                Scope::Dev => cache::development(&stop),
                Scope::Browser => cache::browser_scan(&stop),
                Scope::Home | Scope::Quick => cache::scan(drive.as_slice(), &stop),
                Scope::Disk(root) => cache::scan(&[root], &stop),
            }
        }));
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        if !job.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        let result = self.job.take().unwrap().join().unwrap_or_else(|_| {
            Err(std::io::Error::other(crate::l10n::t(
                "Operação interrompida",
            )))
        });
        self.free = self
            .disks
            .iter()
            .map(|p| {
                cache::free_space(p)
                    .map(amount)
                    .unwrap_or_else(|| p.display().to_string())
            })
            .collect();
        let drive = self.overview.selected().cloned();
        self.overview.refresh(&self.disks);
        if !self.cleaning && self.scope == Scope::Home && self.overview.selected() != drive.as_ref()
        {
            self.start(vec![]);
            return;
        }
        match result {
            Ok(r) if self.cleaning => {
                self.status = crate::localized!(
                    "{} excluídos   /   {} removidos   /   {} falhas",
                    "{} deleted   /   {} removed   /   {} failures",
                    "{} eliminados   /   {} borrados   /   {} errores",
                    r.items.len(),
                    amount(r.items.iter().map(|e| e.bytes).sum()),
                    r.errors.len()
                );
                self.errors.extend(r.errors);
                if self.scope == Scope::Home
                    && let Some(root) = drive
                {
                    self.scope = Scope::Disk(root);
                }
            }
            Ok(mut r) => {
                let exclusions = self.prefs.exclusions();
                r.items.retain(|e| !exclusions.protected(&e.path));
                self.status = crate::localized!(
                    "{} itens encontrados   ·   {} ignorados   ·   {:.1} s",
                    "{} items found   ·   {} skipped   ·   {:.1} s",
                    "{} encontrados   ·   {} omitidos   ·   {:.1} s",
                    r.items.len(),
                    r.skipped,
                    self.started.unwrap().elapsed().as_secs_f32()
                );
                self.rows = r.items.into_iter().map(|e| (e, false)).collect();
                self.reindex();
                if self.scope == Scope::Home {
                    self.overview.aggregate(&self.rows);
                    self.apply_profile();
                    if self.quick {
                        self.quick = false;
                        self.select_profile();
                    }
                }
            }
            Err(e) => {
                self.quick = false;
                self.status = e.to_string()
            }
        }
    }
}
fn sha512_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha512};
    hex(&Sha512::digest(bytes))
}

#[test]
fn standard_sha512_vector() {
    assert_eq!(
        sha512_hex(b"abc"),
        concat!(
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a",
            "2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        )
    );
}
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(bytes))
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut hex, "{byte:02x}").unwrap();
    }
    hex
}
#[test]
fn digest_format_matches_github_and_existing_backup_names() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
fn amount(n: u64) -> String {
    let value = if n < 1024 {
        format!("{n} B")
    } else if n >= 1 << 30 {
        format!("{:.2} GiB", n as f64 / 1073741824.)
    } else if n >= 1 << 20 {
        format!("{:.1} MiB", n as f64 / 1048576.)
    } else {
        format!("{:.1} KiB", n as f64 / 1024.)
    };
    if l10n::language() == 1 {
        value
    } else {
        value.replace('.', ",")
    }
}

fn main() -> eframe::Result {
    admin::handle();
    if admin::elevated() && !std::env::args_os().any(|a| a == "--uninstall") {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        if installation::dialog(
            "A interface inteira está elevada. Abra normalmente para autorizar apenas cada operação. Continuar com privilégios administrativos mesmo assim?",
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) != IDYES
        {
            return Ok(());
        }
    }
    if installation::handled() {
        return Ok(());
    }
    if let Err(e) = library::prepare_data() {
        installation::profile_error(&e);
        return Ok(());
    }
    let mut app = App::default();
    match library::Prefs::read_current() {
        Ok(p) => app.prefs = p,
        Err(_) => app.protected_error = true,
    }
    app.init_tools();
    if !app.protected_error && std::env::args_os().any(|a| a == "--tray") && !tray::wait_for_open()
    {
        return Ok(());
    }
    let rgba = include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba"));
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: rgba.to_vec(),
                width: 128,
                height: 128,
            })
            .with_inner_size([1120., 760.])
            .with_min_inner_size([920., 640.]),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        opts,
        Box::new(move |cc| {
            ui::theme(&cc.egui_ctx);
            app.prefs.appearance.apply(&cc.egui_ctx);
            tray::install(cc);
            app.logo = Some(cc.egui_ctx.load_texture(
                "TR Tweaks",
                egui::ColorImage::from_rgba_unmultiplied([128, 128], rgba),
                egui::TextureOptions::LINEAR,
            ));
            ui::motion::register_logo(&cc.egui_ctx, app.logo.as_ref().unwrap().id());
            app.scope = tray::take_request(true).unwrap_or_default();
            if !app.protected_error
                && std::env::args_os()
                    .nth(1)
                    .is_some_and(|s| s == "--gpu-profiles")
            {
                app.open_page(tools::Page::Performance);
                app.center.performance.gpu_login();
            } else {
                app.start(vec![]);
            }
            if app.protected_error {
                app.center.page = tools::Page::Settings;
            }
            Ok(Box::new(app))
        }),
    )
}
