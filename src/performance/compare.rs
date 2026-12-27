use super::*;
use crate::localized as tr;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::*,
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

struct Process {
    name: String,
    ticks: u64,
    private: Option<u64>,
}
// Include creation time in the identity so a recycled PID cannot inherit usage.
fn processes() -> HashMap<(u32, u64), Process> {
    let mut rows = HashMap::new();
    // Each opened handle is closed in this loop, including failed reads.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return rows;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut entry);
        while ok != 0 {
            let pid = entry.th32ProcessID;
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !h.is_null() {
                let [mut created, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
                if GetProcessTimes(h, &mut created, &mut exit, &mut kernel, &mut user) != 0 {
                    let n = entry
                        .szExeFile
                        .iter()
                        .position(|c| *c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..n]);
                    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                    let mut mem = PROCESS_MEMORY_COUNTERS_EX {
                        cb: size,
                        ..Default::default()
                    };
                    let private = (K32GetProcessMemoryInfo(h, (&raw mut mem).cast(), size) != 0)
                        .then_some(mem.PrivateUsage as u64);
                    rows.insert(
                        (pid, ticks(created)),
                        Process {
                            name,
                            ticks: ticks(kernel) + ticks(user),
                            private,
                        },
                    );
                }
                CloseHandle(h);
            }
            ok = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
    }
    rows
}

struct Sample {
    cpu: f32,
    ram: f32,
    commit: f32,
    apps: Vec<(String, f32, Option<u64>)>,
}

fn capture(cancel: &AtomicBool, seconds: u32) -> Option<Sample> {
    let first = processes();
    let start = Instant::now();
    let (total, idle) = cpu_times()?;
    let mut ram = 0.;
    let mut commit = 0.;
    for i in 1..=seconds {
        let due = start + Duration::from_secs(i.into());
        thread::sleep(due.saturating_duration_since(Instant::now()));
        if cancel.load(Ordering::Relaxed) || due.elapsed() > Duration::from_secs(2) {
            return None;
        }
        let m = memory_info()?;
        ram += (m.PhysicalTotal.checked_sub(m.PhysicalAvailable)?) as f64 * m.PageSize as f64;
        commit += m.CommitTotal as f64 * m.PageSize as f64;
    }
    let (end, end_idle) = cpu_times()?;
    let elapsed = end.checked_sub(total)?;
    let cpu = usage(elapsed, end_idle.checked_sub(idle)?)? * 100.;
    let mut grouped = HashMap::<String, (u64, Option<u64>)>::new();
    for (id, p) in processes() {
        let Some(old) = first.get(&id) else { continue };
        let row = grouped.entry(p.name).or_insert((0, Some(0)));
        row.0 += p.ticks.saturating_sub(old.ticks);
        row.1 = row.1.zip(p.private).map(|(a, b)| a + b);
    }
    let mut apps: Vec<_> = grouped
        .into_iter()
        .map(|(name, (ticks, mem))| (name, 100. * ticks as f32 / elapsed as f32, mem))
        .collect();
    apps.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));
    let divisor = seconds as f64 * 1073741824.;
    Some(Sample {
        cpu,
        ram: (ram / divisor) as f32,
        commit: (commit / divisor) as f32,
        apps,
    })
}
const SECONDS: u32 = 30;
struct Run {
    start: Instant,
    cancel: Arc<AtomicBool>,
    job: JoinHandle<Option<Sample>>,
    slot: usize,
}
#[derive(Default)]
pub(super) struct Compare {
    samples: [Option<Sample>; 2],
    run: Option<Run>,
    failed: bool,
    sort_ram: bool,
}
impl Compare {
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        if self.run.as_ref().is_some_and(|r| r.job.is_finished()) {
            let r = self.run.take().unwrap();
            let sample = r.job.join().ok().flatten();
            if !r.cancel.load(Ordering::Relaxed) {
                self.failed = sample.is_none();
                if let Some(data) = sample {
                    if r.slot == 0 {
                        self.samples[1] = None;
                    }
                    self.samples[r.slot] = Some(data);
                }
            }
        }
        card(
            ui,
            &tr!("Antes e depois", "Before and after", "Antes y después"),
            |ui| {
                ui.label(tr!("Meça 30 s, faça um ajuste e repita a mesma atividade. Você pode minimizar o app. Os resultados duram até sair.","Measure 30 s, change one setting and repeat the same activity. You can minimize the app. Results last until exit.","Mide 30 s, cambia un ajuste y repite la misma actividad. Puedes minimizar la aplicación. Los datos duran hasta salir."));
                if let Some(r) = &self.run {
                    ui.ctx().request_repaint_after(Duration::from_millis(150));
                    let elapsed = r.start.elapsed().as_secs_f32().min(SECONDS as f32);
                    ui.add(
                        egui::ProgressBar::new(elapsed / SECONDS as f32)
                            .fill(CYAN)
                            .text(format!(
                                "{}   ·   {elapsed:.0} / {SECONDS} s",
                                if r.slot == 0 { "A" } else { "B" }
                            )),
                    );
                    if ui.button(tr!("Cancelar", "Cancel", "Cancelar")).clicked() {
                        r.cancel.store(true, Ordering::Relaxed);
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (i, label) in [
                            tr!("A · Medir antes", "A · Before", "A · Antes"),
                            tr!("B · Medir depois", "B · After", "B · Después"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            if ui
                                .add_enabled(
                                    i == 0 || self.samples[0].is_some(),
                                    crate::ui::button(label, self.samples[0].is_some() == (i == 1)),
                                )
                                .clicked()
                            {
                                let cancel = Arc::new(AtomicBool::new(false));
                                let stop = cancel.clone();
                                self.failed = false;
                                self.run = Some(Run {
                                    start: Instant::now(),
                                    slot: i,
                                    cancel,
                                    job: thread::spawn(move || capture(&stop, SECONDS)),
                                });
                                ui.ctx().request_repaint();
                            }
                        }
                        if self.samples[0].is_some()
                            && self.run.is_none()
                            && ui.button(tr!("Limpar", "Clear", "Borrar")).clicked()
                        {
                            self.samples = [None, None];
                        }
                    });
                }
                if self.failed {
                    tip(
                        ui,
                        tr!(
                            "Coleta interrompida. Repita a medição.",
                            "Sampling failed. Try again.",
                            "Medición interrumpida. Reintenta."
                        ),
                    );
                }
                if let Some(a) = &self.samples[0] {
                    let b = self.samples[1].as_ref();
                    table(
                        ui,
                        &[
                            ("CPU (%)", a.cpu, b.map(|s| s.cpu)),
                            ("RAM (GiB)", a.ram, b.map(|s| s.ram)),
                            ("Commit (GiB)", a.commit, b.map(|s| s.commit)),
                        ],
                    );
                    ui.weak(tr!("Médias do sistema. A diferença de CPU é em pontos percentuais. Menor uso não prova ganho de FPS.","System averages. CPU delta is in percentage points. Lower usage does not prove higher FPS.","Promedios del sistema. CPU en puntos porcentuales. Menor uso no garantiza más FPS."));
                }
            },
        );
        if let Some(s) = self.samples[1].as_ref().or(self.samples[0].as_ref()) {
            card(
                ui,
                &tr!(
                    "Aplicativos na última medição",
                    "Apps in last run",
                    "Aplicaciones en la última medición"
                ),
                |ui| {
                    ui.horizontal(|ui| {
                        motion::choice(ui, &mut self.sort_ram, false, "CPU");
                        motion::choice(
                            ui,
                            &mut self.sort_ram,
                            true,
                            tr!("Memória privada", "Private memory", "Memoria privada"),
                        );
                    });
                    let mut rows: Vec<_> = s.apps.iter().collect();
                    if self.sort_ram {
                        rows.sort_by_key(|r| std::cmp::Reverse(r.2));
                    }
                    for (name, cpu, mem) in rows.into_iter().take(8) {
                        ui.horizontal(|ui| {
                            ui.colored_label(CYAN, format!("{cpu:.1}%"));
                            ui.label(name);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.label(mem.map_or("—".into(), amount)),
                            );
                        });
                    }
                    ui.weak(tr!("Processos acessíveis presentes no início e no fim, por nome. Memória privada no fim da coleta.","Accessible processes present at both ends, grouped by name. Private memory at end.","Procesos accesibles al inicio y al final, por nombre. Memoria privada al final."));
                },
            );
        }
    }
}

#[test]
fn short_run() {
    let sample = capture(&AtomicBool::new(false), 1).unwrap();
    assert!((0.0..=100.).contains(&sample.cpu));
    assert!(sample.ram > 0. && sample.commit > 0. && !sample.apps.is_empty());
}

#[test]
#[ignore = "Read two 30 s samples using live Windows counters"]
fn complete_comparison() {
    let mut panel = Compare::default();
    for slot in &mut panel.samples {
        let s = capture(&AtomicBool::new(false), SECONDS).unwrap();
        assert!(s.ram > 0. && s.commit > 0. && s.apps.iter().any(|p| p.2.is_some()));
        println!(
            "{} apps, CPU {:.1}%, RAM {:.2} GiB",
            s.apps.len(),
            s.cpu,
            s.ram
        );
        *slot = Some(s);
    }
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let out = crate::ui::test_frame(&ctx, Default::default(), |ui| panel.show(ui));
    assert!(!out.shapes.is_empty());
}
