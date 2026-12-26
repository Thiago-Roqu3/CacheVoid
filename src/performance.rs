use crate::{
    amount, cache, egui,
    l10n::t,
    ui::{CARD, CYAN, bold, frame},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

#[derive(Default)]
pub struct Monitor {
    last: Option<(Instant, u64, u64)>,
    cpu: Option<f32>,
    memory: Option<(u64, u64)>,
    volumes: Vec<(PathBuf, u64, u64)>,
    failed: bool,
    tab: usize,
    energy: crate::diagnostics::Energy,
    game: crate::preferences::Game,
    prefs: crate::preferences::Preferences,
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
fn meter(ui: &mut egui::Ui, name: &str, value: Option<f32>, detail: &str) {
    frame(CARD, 16).corner_radius(18.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(name).font(bold(17.)));
            ui.label(detail);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.colored_label(
                    CYAN,
                    value.map_or_else(|| "—".into(), |v| format!("{:.0}%", 100. * v)),
                );
            });
        });
        ui.add_space(6.);
        ui.add(
            egui::ProgressBar::new(value.unwrap_or_default())
                .fill(CYAN)
                .desired_width(ui.available_width())
                .desired_height(9.),
        );
    });
}
impl Monitor {
    fn sample(&mut self, disks: &[PathBuf]) {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|(at, ..)| at.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        let (mut idle, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // Windows includes idle ticks in kernel time.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
            let total = ticks(kernel) + ticks(user);
            let idle = ticks(idle);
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
        let mut m = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        self.memory = (unsafe { GlobalMemoryStatusEx(&mut m) } != 0)
            .then_some((m.ullAvailPhys, m.ullTotalPhys));
        self.volumes = disks
            .iter()
            .filter_map(|p| cache::space(p).map(|(free, total)| (p.clone(), free, total)))
            .collect();
    }
    pub fn show(&mut self, ui: &mut egui::Ui, disks: &[PathBuf]) {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in [
                crate::localized!("Visão geral", "Overview", "Resumen"),
                crate::localized!(
                    "Ajustes reversíveis",
                    "Reversible settings",
                    "Ajustes reversibles"
                ),
                crate::localized!("Diagnósticos", "Diagnostics", "Diagnósticos"),
                "Windows".into(),
                "Benchmark FPS".into(),
                "GPU".into(),
                crate::localized!("Energia", "Power", "Energía"),
                crate::localized!("Manutenção", "Maintenance", "Mantenimiento"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, label);
            }
        });
        ui.separator();
        match self.tab {
            1 => return self.prefs.show(ui),
            2 => return self.diag.show(ui),
            3 => return self.diag.panels(ui),
            4 => return self.diag.fps(ui),
            5 => return self.game.show(ui),
            6 => return self.energy.show(ui),
            7 => return self.diag.maintenance(ui),
            _ => {}
        }
        self.sample(disks);
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        ui.add_space(8.);
        meter(ui, "CPU", self.cpu, "");
        if let Some((free, total)) = self.memory {
            meter(
                ui,
                t("Memória"),
                usage(total, free),
                &format!("{} / {}", amount(total.saturating_sub(free)), amount(total)),
            );
        }
        for (p, free, total) in &self.volumes {
            meter(
                ui,
                &p.display().to_string(),
                usage(*total, *free),
                &format!(
                    "{} / {}",
                    amount(total.saturating_sub(*free)),
                    amount(*total)
                ),
            );
        }
        ui.add_space(12.);
        ui.label(crate::localized!("Confira os processos que mais consomem CPU e memória. Desative na inicialização apenas aplicativos que você reconhece.","Review CPU and memory use. Only disable startup apps you recognize.","Revisa el uso de CPU y memoria. Desactiva al inicio solo las aplicaciones que reconozcas."));
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(crate::ui::button(t("Gerenciador de Tarefas"), false))
                .clicked()
            {
                self.failed = system_file("Taskmgr.exe")
                    .is_none_or(|path| std::process::Command::new(path).spawn().is_err());
            }
            for (label, target) in [
                (
                    "Aplicativos de inicialização",
                    windows_sys::w!("ms-settings:startupapps"),
                ),
                ("Modo de energia", windows_sys::w!("ms-settings:powersleep")),
            ] {
                if ui.add(crate::ui::button(t(label), false)).clicked() {
                    self.failed = unsafe {
                        ShellExecuteW(
                            std::ptr::null_mut(),
                            std::ptr::null(),
                            target,
                            std::ptr::null(),
                            std::ptr::null(),
                            SW_SHOWNORMAL,
                        )
                    } as isize
                        <= 32;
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
    assert!(!m.volumes.is_empty());
    std::thread::sleep(Duration::from_millis(1050));
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let output = ctx.run(Default::default(), |ctx| {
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
    for i in 1..=7 {
        m.tab = i;
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| m.show(ui, &[]));
        });
        assert!(!out.shapes.is_empty());
    }
}
