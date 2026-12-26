#![windows_subsystem = "windows"]
mod analyzer;
mod app_icons;
mod cache;
mod diagnostics;
mod guard;
mod l10n;
mod library;
mod locks;
mod overview;
mod performance;
mod preferences;
mod tools;
mod tray;
mod ui;
mod updates;
use eframe::egui::{self, Color32 as C, RichText as T};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

const RED: C = C::from_rgb(255, 116, 114);
const DIM: C = C::from_rgb(158, 171, 196);
#[derive(Default, Clone, PartialEq)]
enum Scope {
    Temp,
    Quick,
    #[default]
    Home,
    Browser,
    Dev,
    All,
    Disk(PathBuf),
}
#[derive(Default)]
struct App {
    rows: Vec<(cache::Entry, bool)>,
    scope: Scope,
    prefs: library::Prefs,
    center: tools::Center,
    before: Vec<(PathBuf, u64, u64)>,
    records: Vec<library::Receipt>,
    source: String,
    protected_error: bool,
    acknowledge: bool,
    quick: bool,
    guard: guard::Guard,
    overview: overview::Overview,
    ide_path: String,
    custom: bool,
    editing_ide: bool,
    icons: Option<Icons>,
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
            && (!self.confirm || !self.acknowledge || self.protected_error || self.job.is_some())
        {
            return;
        }
        self.started = Some(std::time::Instant::now());
        self.search_keys.clear();
        self.center.reset_groups();
        self.confirm = false;
        self.acknowledge = false;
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
        if self.cleaning {
            self.before = self
                .disks
                .iter()
                .filter_map(|d| cache::space(d).map(|(free, total)| (d.clone(), free, total)))
                .collect();
        }
        let custom = (scope == Scope::Dev && self.custom)
            .then(|| PathBuf::from(self.ide_path.trim().trim_matches('"')));
        if overview::full(&scope) {
            self.overview.available = 0;
            self.overview.candidates.clear();
            self.overview.apps.clear();
        }
        self.overview.refresh(&self.disks);
        self.rows.clear();
        self.status = if self.cleaning {
            crate::l10n::t("Excluindo e verificando…")
        } else {
            crate::l10n::t("Analisando…")
        }
        .into();
        self.job = Some(thread::spawn(move || {
            if !entries.is_empty() {
                return cache::clean_with(&entries, &prefs);
            }
            match scope {
                Scope::Temp => cache::app_files(&stop),
                Scope::Dev if custom.is_some() => cache::ide::custom(&custom.unwrap(), &stop),
                Scope::Dev => cache::development(&stop),
                Scope::Browser => cache::browser_scan(&stop),
                Scope::Home | Scope::Quick | Scope::All => cache::scan(&cache::disks()?, &stop),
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
        self.overview.refresh(&self.disks);
        match result {
            Ok(r) if self.cleaning => {
                let receipt = library::Receipt::measured(
                    &r.items,
                    r.errors.len(),
                    &self.before,
                    &self.overview.volumes,
                    self.source.clone(),
                );
                self.records.insert(0, receipt);
                self.records.truncate(100);
                if library::save("reports.json", &self.records).is_err() {
                    self.errors
                        .push(crate::l10n::t("Falha ao gravar histórico").into());
                }
                if !r.items.is_empty() {
                    self.overview
                        .record(Some(r.items.iter().map(|e| e.bytes).sum()));
                }
                self.status = crate::localized!(
                    "{} excluídos   /   {} removidos   /   {} falhas",
                    "{} deleted   /   {} removed   /   {} failures",
                    "{} eliminados   /   {} borrados   /   {} errores",
                    r.items.len(),
                    amount(r.items.iter().map(|e| e.bytes).sum()),
                    r.errors.len()
                );
                self.errors.extend(r.errors);
                self.center.page = tools::Page::History;
            }
            Ok(mut r) => {
                r.items.retain(|e| !self.prefs.protected(&e.path));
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
                if overview::full(&self.scope) {
                    self.overview.aggregate(&self.rows);
                    self.overview.record(None);
                    self.apply_profile();
                    self.guard.observe(&self.overview, &self.prefs);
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
fn amount(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n >= 1 << 30 {
        format!("{:.2} GiB", n as f64 / 1073741824.).replace(".", ",")
    } else if n >= 1 << 20 {
        format!("{:.1} MiB", n as f64 / 1048576.).replace(".", ",")
    } else {
        format!("{:.1} KiB", n as f64 / 1024.).replace(".", ",")
    }
}

struct Icons {
    logo: egui::TextureHandle,
    temp: egui::TextureHandle,
    browser: egui::TextureHandle,
    development: egui::TextureHandle,
}
impl Icons {
    fn load(ctx: &egui::Context, logo: &[u8]) -> Self {
        let load = |name: &str, rgba: &[u8]| {
            ctx.load_texture(
                name,
                egui::ColorImage::from_rgba_unmultiplied([128, 128], rgba),
                egui::TextureOptions::LINEAR,
            )
        };
        Self {
            logo: load("CacheVoid", logo),
            temp: load(
                "Temp",
                include_bytes!(concat!(env!("OUT_DIR"), "/Temp.rgba")),
            ),
            browser: load(
                "Browser",
                include_bytes!(concat!(env!("OUT_DIR"), "/Browser.rgba")),
            ),
            development: load("dev", include_bytes!(concat!(env!("OUT_DIR"), "/dev.rgba"))),
        }
    }
    fn tab(&self, scope: &Scope) -> Option<&egui::TextureHandle> {
        match scope {
            Scope::Temp => Some(&self.temp),
            Scope::Browser => Some(&self.browser),
            Scope::Dev => Some(&self.development),
            Scope::Quick | Scope::Home | Scope::Disk(_) | Scope::All => None,
        }
    }
}
fn main() -> eframe::Result {
    let mut app = App::default();
    match library::load("settings.json") {
        Ok(p) => app.prefs = p,
        Err(_) => app.protected_error = true,
    }
    app.init_tools();
    if !app.protected_error
        && std::env::args_os().any(|a| a == "--tray")
        && !tray::wait_for_open(&mut app)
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
        "CacheVoid",
        opts,
        Box::new(move |cc| {
            ui::theme(&cc.egui_ctx);
            tray::install(cc);
            app.icons = Some(Icons::load(&cc.egui_ctx, rgba));
            app.records = library::load("reports.json").unwrap_or_default();
            app.overview.load();
            if !app.guard.running() {
                app.guard.configure(&app.prefs);
            }
            app.scope = tray::take_request(true).unwrap_or_default();
            app.start(vec![]);
            if app.protected_error {
                app.center.page = tools::Page::Settings;
            }
            Ok(Box::new(app))
        }),
    )
}
