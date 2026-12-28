use crate::{
    amount, cache, egui,
    l10n::t,
    ui::{CARD, CYAN, IRIS, bold, frame, icon, motion},
};
use egui::{Color32 as Color, RichText, Stroke, pos2, vec2};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION},
        Threading::GetSystemTimes,
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

#[derive(Default)]
pub struct Monitor {
    lab: lab::Lab,
    gpu: gpu::Panel,
    mini: mini::Mini,
    games: session::Panel,
    checks: Vec<crate::preferences::GameCheck>,
    last: Option<(Instant, u64, u64)>,
    cpu: Option<f32>,
    memory: Option<(u64, u64)>,
    committed: Option<(u64, u64)>,
    hz: Option<u32>,
    volumes_at: Option<Instant>,
    volumes: Vec<(PathBuf, u64, u64)>,
    history: std::collections::VecDeque<[Option<f32>; 2]>,
    failed: bool,
    tab: usize,
    startup: crate::startup::Panel,
    internet: crate::internet::Panel,
    energy: crate::diagnostics::Energy,
    prefs: crate::preferences::Preferences,
    advanced: advanced::Panel,
    diag: crate::diagnostics::Diagnostics,
}
fn ticks(v: FILETIME) -> u64 {
    (u64::from(v.dwHighDateTime) << 32) | u64::from(v.dwLowDateTime)
}
fn usage(total: u64, idle: u64) -> Option<f32> {
    if total == 0 || idle > total {
        return None;
    }
    Some((total - idle) as f32 / total as f32)
}
const MUTED: Color = Color::from_rgb(163, 169, 181);
const WINDOW: usize = 60;
fn chart(
    ui: &mut egui::Ui,
    name: &str,
    detail: String,
    history: &std::collections::VecDeque<[Option<f32>; 2]>,
    channel: usize,
    color: Color,
) {
    frame(CARD, 18).corner_radius(22.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).font(bold(16.)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(detail).size(13.).color(MUTED));
            });
        });
        let value = history.back().and_then(|row| row[channel]);
        ui.label(
            RichText::new(value.map_or_else(|| "—".into(), |v| format!("{:.0}%", 100. * v)))
                .font(bold(36.))
                .color(color),
        );
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 58.), egui::Sense::hover());
        let p = ui.painter();
        for f in [0., 0.5, 1.] {
            let y = rect.top() + rect.height() * f;
            p.hline(rect.x_range(), y, Stroke::new(1_f32, Color::from_gray(47)));
        }
        let dx = rect.width() / history.len().saturating_sub(1).max(1) as f32;
        let mut previous: Option<egui::Pos2> = None;
        for (i, row) in history.iter().enumerate() {
            let Some(v) = row[channel] else {
                previous = None;
                continue;
            };
            let point = pos2(
                rect.right() - dx * (history.len() - 1 - i) as f32,
                rect.bottom() - v * rect.height(),
            );
            if let Some(a) = previous {
                let mut mesh = egui::Mesh::default();
                for pt in [a, point] {
                    mesh.colored_vertex(pt, color.gamma_multiply(0.28));
                    mesh.colored_vertex(pos2(pt.x, rect.bottom()), Color::TRANSPARENT);
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(1, 2, 3);
                p.add(mesh);
                p.line_segment([a, point], Stroke::new(2_f32, color));
            }
            previous = Some(point);
        }
        if let Some(end) = previous {
            p.circle_filled(end, 4., color);
        }
        if let Some(pointer) = response.hover_pos() {
            let offset = ((rect.right() - pointer.x) / dx).round() as usize;
            if let Some(Some(v)) = history.iter().rev().nth(offset).map(|row| row[channel]) {
                let x = rect.right() - offset as f32 * dx;
                p.vline(x, rect.y_range(), Stroke::new(1_f32, MUTED));
                response.on_hover_text(format!("-{offset} s   ·   {:.1}%", v * 100.));
            }
        }
    });
}
pub(crate) fn open_settings(uri: &'static str) -> bool {
    let uri = uri.encode_utf16().chain([0]).collect::<Vec<_>>();
    (unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    }) as isize
        > 32
}
pub(crate) fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.);
    ui.label(RichText::new(title).font(bold(18.)));
}
pub(crate) mod advanced;
mod compare;
mod frames;
mod gpu;
pub(crate) use gpu::{
    AmdGraphicsRequest, IntelRequest, NvidiaRequest, RadeonSelection, Replay, run_geforce,
    run_graphics, run_intel3d, run_nvidia, run_radeon,
};
mod hardware;
mod lab;
mod mini;
mod pressure;
mod review;
mod session;
use lab::{card, table, tip};

fn cpu_times() -> Option<(u64, u64)> {
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    // Kernel time includes idle ticks.
    (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0)
        .then(|| (ticks(kernel) + ticks(user), ticks(idle)))
}
fn memory_info() -> Option<PERFORMANCE_INFORMATION> {
    let mut m = PERFORMANCE_INFORMATION::default();
    let size = size_of::<PERFORMANCE_INFORMATION>() as u32;
    (unsafe { GetPerformanceInfo(&mut m, size) } != 0 && m.PageSize > 0 && m.PhysicalTotal > 0)
        .then_some(m)
}
pub(crate) fn tabs() -> [(usize, &'static str, String); 8] {
    use crate::localized as tr;
    [
        (0, "\u{e9d9}", tr!("Visão geral", "Overview", "Resumen")),
        (6, "\u{e7f4}", "GPU".into()),
        (7, "\u{e9e9}", tr!("Avançado", "Advanced", "Avanzado")),
        (4, "\u{e701}", "Internet".into()),
        (5, "\u{e768}", tr!("Inicialização", "Startup", "Inicio")),
        (1, "\u{e713}", tr!("Ajustes", "Settings", "Ajustes")),
        (2, "\u{e945}", tr!("Energia", "Power", "Energía")),
        (
            3,
            "\u{e90f}",
            tr!("Manutenção", "Maintenance", "Mantenimiento"),
        ),
    ]
}
impl Monitor {
    pub fn offer_energy_plan(&mut self, ui: &egui::Ui) -> bool {
        if self.energy.first_open(ui) {
            self.tab = 2;
            return true;
        }
        false
    }
    pub(crate) fn gpu_login(&mut self) {
        self.go_to(6);
        self.gpu.login();
    }
    pub(crate) fn gpu_tick(&mut self, ctx: &egui::Context) {
        self.gpu.geforce.tick(ctx);
    }
    pub(crate) fn go_to(&mut self, tab: usize) {
        self.tab = tab;
        if tab == 0 {
            self.lab.page = 0;
        }
    }
    pub(crate) fn usage(&self) -> [Option<f32>; 2] {
        self.history.back().copied().unwrap_or_default()
    }
    pub(crate) fn recent(&self, index: usize) -> impl ExactSizeIterator<Item = Option<f32>> + '_ {
        self.history
            .iter()
            .rev()
            .take(24)
            .rev()
            .map(move |point| point[index])
    }
    pub(crate) fn memory_used(&self) -> Option<u64> {
        self.memory.map(|(free, total)| total.saturating_sub(free))
    }
    pub(crate) fn refresh_usage(&mut self) {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|(at, ..)| at.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        if let Some((total, idle)) = cpu_times() {
            self.cpu = self
                .last
                .replace((now, total, idle))
                .and_then(|(at, t, i)| {
                    if at.elapsed() > Duration::from_secs(4) {
                        return None;
                    }
                    usage(total.checked_sub(t)?, idle.checked_sub(i)?)
                });
        } else {
            self.last = None;
            self.cpu = None;
        }
        let m = memory_info().unwrap_or_default();
        let bytes = |used: usize, limit: usize| {
            if m.PageSize == 0 || limit == 0 || used > limit {
                return None;
            }
            Some((
                used.checked_mul(m.PageSize)? as u64,
                limit.checked_mul(m.PageSize)? as u64,
            ))
        };
        self.memory = bytes(m.PhysicalAvailable, m.PhysicalTotal);
        self.committed = bytes(m.CommitTotal, m.CommitLimit);
        if self.last.is_none() || self.cpu.is_none() {
            self.history.clear();
        }
        if self.history.len() == WINDOW {
            self.history.pop_front();
        }
        self.history
            .push_back([self.cpu, self.memory.and_then(|(f, t)| usage(t, f))]);
    }
    fn sample(&mut self, disks: &[PathBuf]) {
        self.refresh_usage();
        if self
            .volumes_at
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.volumes_at = Some(Instant::now());
        use windows_sys::Win32::Graphics::Gdi::{
            DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
        };
        let mut mode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        self.hz =
            (unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) }
                != 0
                && mode.dmDisplayFrequency > 1)
                .then_some(mode.dmDisplayFrequency);
        self.volumes = disks
            .iter()
            .filter_map(|p| cache::space(p).map(|(free, total)| (p.clone(), free, total)))
            .collect();
    }
    pub fn show(&mut self, ui: &mut egui::Ui, disks: &[PathBuf]) {
        let actions = tabs();
        let origin = ui.cursor().min;
        let mut targets = [egui::Rect::NOTHING; 8];
        ui.columns(actions.len(), |cols| {
            for (col, (i, glyph, label)) in cols.iter_mut().zip(actions) {
                let hit = crate::ui::panel::tile(col, glyph, &label, self.tab == i);
                targets[i] = hit.rect;
                if hit.clicked() {
                    self.go_to(i);
                }
            }
        });
        motion::tab_indicator(ui, origin, targets[self.tab]);
        ui.add_space(8.);
        crate::ui::motion::reveal(ui, "performance", self.tab);
        if self.tab != 0 {
            self.lab.reset_mouse();
        }
        // These views scroll only their content so the actions stay in reach.
        match self.tab {
            7 => return self.advanced.show(ui),
            1 => return self.prefs.show(ui),
            4 => return self.internet.show(ui),
            5 => return self.startup.show(ui),
            _ => {}
        }
        if self.tab == 0 {
            self.lab.navigation(ui);
        }
        egui::ScrollArea::vertical()
            .id_salt(("performance", self.tab, self.lab.page))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.);
                self.content(ui, disks)
            });
    }
    fn content(&mut self, ui: &mut egui::Ui, disks: &[PathBuf]) {
        match self.tab {
            2 => return self.energy.show(ui),
            3 => return self.diag.maintenance(ui),
            6 => return self.gpu.show(ui),
            _ => {}
        }
        let progress = motion::reveal(ui, "overview-mode", self.lab.page);
        if self.lab.page != 0 {
            if self.lab.page == 1 {
                self.sample(disks);
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
            let mut lab = std::mem::take(&mut self.lab);
            lab.show(ui, self);
            self.lab = lab;
            return;
        }
        self.sample(disks);
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let memory = self.memory.map_or_else(String::new, |(free, total)| {
            format!("{} / {}", amount(total.saturating_sub(free)), amount(total))
        });
        let n = self.history.len();
        let with_case = ui.available_width() >= 800.;
        frame(Color::from_rgb(8, 14, 24), 12)
            .corner_radius(24.)
            .stroke(Stroke::new(1., Color::from_rgb(37, 58, 81)))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(if with_case { 3 } else { 2 }, |cols| {
                    chart(
                        &mut cols[0],
                        "CPU",
                        if self.cpu.is_none() {
                            crate::localized!("Medindo…", "Measuring…", "Midiendo…")
                        } else {
                            crate::localized!("Últimos {n} s", "Last {n} s", "Últimos {n} s")
                        },
                        &self.history,
                        0,
                        CYAN,
                    );
                    if with_case {
                        crate::ui::panel::monitor_case(&mut cols[1], progress);
                    }
                    chart(
                        cols.last_mut().unwrap(),
                        t("Memória"),
                        memory,
                        &self.history,
                        1,
                        IRIS,
                    );
                });
            });
        ui.add_space(4.);
        self.review_ui(ui);
        ui.add_space(6.);
        frame(CARD,14).corner_radius(18.).show(ui,|ui|{
            ui.set_width(ui.available_width());
            if let Some((used,limit)) = self.committed {
                let high = used >= limit - limit/10;
                ui.horizontal_wrapped(|ui|{
                    ui.label(crate::localized!("Memória comprometida","Committed memory","Memoria comprometida"));
                    ui.colored_label(if high {Color::from_rgb(255,192,105)}else{IRIS},format!("{} / {}",amount(used),amount(limit)));
                });
                if high {
                    ui.label(crate::localized!("Perto do limite. Revise os apps abertos e a configuração da memória virtual.","Near the limit. Check running apps and virtual memory settings.","Cerca del límite. Revisa las aplicaciones abiertas y la memoria virtual."));
                }else{
                    ui.weak(crate::localized!("O limite considera a RAM e os arquivos de paginação.","The limit includes RAM and paging files.","El límite incluye la RAM y los archivos de paginación."));
                }
                ui.separator();
            }
            ui.horizontal_wrapped(|ui|{
                ui.label(crate::localized!("Tela principal","Primary display","Pantalla principal"));
                if let Some(hz)=self.hz { ui.colored_label(CYAN,format!("{hz} Hz")); }
                if ui.button(crate::localized!("Revisar taxa de atualização","Check refresh rate","Revisar frecuencia")).clicked(){
                    self.failed = !open_settings("ms-settings:display-advanced");
                }
            });
        });
        section(
            ui,
            &crate::localized!("Armazenamento", "Storage", "Almacenamiento"),
        );
        frame(CARD, 18).corner_radius(20.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.volumes.is_empty() {
                ui.weak(crate::localized!(
                    "Sem discos disponíveis",
                    "No drives available",
                    "Sin discos disponibles"
                ));
            }
            for (i, (path, free, total)) in self.volumes.iter().enumerate() {
                if i > 0 {
                    ui.add_space(6.);
                }
                let used = usage(*total, *free).unwrap_or_default();
                let accent = if used >= 0.9 {
                    Color::from_rgb(255, 182, 106)
                } else {
                    CYAN
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new("\u{eda2}").font(icon(18.)).color(accent));
                    ui.label(RichText::new(path.display().to_string()).font(bold(16.)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let f = amount(*free);
                        let t = amount(*total);
                        ui.colored_label(
                            MUTED,
                            crate::localized!(
                                "{f} livres de {t}",
                                "{f} free of {t}",
                                "{f} libres de {t}"
                            ),
                        );
                    });
                });
                let (r, hit) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 7.), egui::Sense::hover());
                let fill = crate::ui::motion::value(ui, hit.id.with("capacity"), used);
                ui.painter().rect_filled(r, 4., Color::from_gray(56));
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(r.min, vec2(fill * r.width(), r.height())),
                    4.,
                    accent,
                );
                hit.on_hover_text(format!("{:.1}%", 100. * used));
            }
        });
        section(ui, "Windows");
        enum Shortcut {
            Tasks,
            Startup,
            Power,
        }
        ui.columns(3, |cols| {
            for (col, (glyph, label, target)) in cols.iter_mut().zip([
                ("\u{e9d9}", "Gerenciador de Tarefas", Shortcut::Tasks),
                (
                    "\u{e768}",
                    "Gerenciador de inicialização",
                    Shortcut::Startup,
                ),
                ("\u{e945}", "Modo de energia", Shortcut::Power),
            ]) {
                let mut job = egui::text::LayoutJob::default();
                job.append(glyph, 0., egui::TextFormat::simple(icon(19.), CYAN));
                job.append("\n", 0., egui::TextFormat::simple(bold(6.), CYAN));
                job.append(
                    t(label),
                    0.,
                    egui::TextFormat::simple(bold(14.), Color::from_gray(235)),
                );
                if col
                    .add(
                        egui::Button::new(job)
                            .min_size(vec2(col.available_width(), 82.))
                            .corner_radius(18.),
                    )
                    .clicked()
                {
                    self.failed = match target {
                        Shortcut::Startup => {
                            self.tab = 5;
                            false
                        }
                        Shortcut::Tasks => system_file("Taskmgr.exe")
                            .is_none_or(|path| std::process::Command::new(path).spawn().is_err()),
                        Shortcut::Power => !open_settings("ms-settings:powersleep"),
                    };
                }
            }
        });
        if self.failed {
            ui.label(t("Não foi possível abrir o painel do Windows."));
        }
    }
}
#[test]
fn load_from_ticks() {
    assert_eq!(usage(100, 25), Some(0.75));
    assert_eq!(usage(0, 0), None);
    assert_eq!(usage(50, 51), None);
    assert_eq!(usage(100, 100), Some(0.));
}

pub fn system_file(name: &str) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buf = [0u16; 512];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])).join(name))
}
#[test]
fn windows_monitor() {
    assert!(system_file("Taskmgr.exe").unwrap().is_file());
    let mut m = Monitor::default();
    let drives = cache::disks().unwrap();
    m.sample(&drives);
    assert!(
        m.memory
            .is_some_and(|(free, total)| total >= free && total > 0)
    );
    assert!(
        m.committed
            .is_some_and(|(used, limit)| used > 0 && used <= limit)
    );
    assert!(m.hz.is_none_or(|hz| hz > 1));
    assert!(!m.volumes.is_empty());
    std::thread::sleep(Duration::from_millis(1050));
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let output = crate::ui::test_frame(&ctx, Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| m.show(ui, &drives));
    });
    assert!(!output.shapes.is_empty());
    assert!(m.cpu.is_some_and(|usage| (0.0..=1.).contains(&usage)));
}
#[test]
fn performance_tabs_render() {
    let mut m = Monitor::default();
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    for i in 1..=4 {
        m.tab = i;
        let out = crate::ui::test_frame(&ctx, Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| m.show(ui, &[]));
        });
        assert!(!out.shapes.is_empty());
    }
}
