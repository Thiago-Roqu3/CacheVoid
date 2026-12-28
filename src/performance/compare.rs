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

#[derive(serde::Serialize, serde::Deserialize)]
struct Sample {
    date: String,
    pressure: [Option<f32>; 3],
    #[serde(skip)]
    sensors: Vec<String>,
    cpu: f32,
    ram: f32,
    commit: f32,
    #[serde(skip)]
    apps: Vec<(String, f32, Option<u64>)>,
}

fn capture(cancel: &AtomicBool, seconds: u32) -> Option<Sample> {
    let mut counters = pressure::Counters::open();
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
        if let Some(c) = &mut counters {
            c.sample();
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
    let sensors = gpu_snapshot();
    Some(Sample {
        date: crate::overview::now(),
        pressure: counters.map(|v| v.means()).unwrap_or_default(),
        sensors,
        cpu,
        ram: (ram / divisor) as f32,
        commit: (commit / divisor) as f32,
        apps,
    })
}
fn gpu_snapshot() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    let Some(tool) = system_file("nvidia-smi.exe").filter(|p| p.is_file()) else {
        return vec![];
    };
    let Ok(out) = std::process::Command::new(&tool)
        .current_dir(tool.parent().unwrap())
        .args([
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader",
        ])
        .creation_flags(0x08000000)
        .output()
    else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let fields = line.split(", ").collect::<Vec<_>>();
            let [gpu, load, used, total, temp] = fields.as_slice() else {
                return None;
            };
            Some(format!(
                "{gpu}   ·   {load}   ·   VRAM {used} / {total}   ·   {temp} °C"
            ))
        })
        .collect()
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
    note: String,
}
impl Compare {
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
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
                ui.label(tr!("Meça 30 s, faça um ajuste e repita a mesma atividade. Você pode minimizar o app. Salve A para comparar após reiniciar.","Measure 30 s, change one setting and repeat the same activity. You can minimize the app. Save A to compare after reboot.","Mide 30 s, cambia un ajuste y repite la misma actividad. Puedes minimizar la aplicación. Guarda A para comparar al reiniciar."));
                if let Some(r) = &self.run {
                    ui.ctx().request_repaint_after(Duration::from_millis(150));
                    let elapsed = r.start.elapsed().as_secs_f32().min(SECONDS as f32);
                    ui.add(
                        egui::ProgressBar::new(elapsed / SECONDS as f32).text(format!(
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
                if self.run.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(a) = &self.samples[0]
                            && ui.button(tr!("Salvar A", "Save A", "Guardar A")).clicked()
                        {
                            self.note = match crate::library::save("before.json", a) {
                                Ok(()) => tr!(
                                    "Médias salvas sem nomes dos processos.",
                                    "Averages saved without process names.",
                                    "Medias guardadas sin nombres de procesos."
                                ),
                                Err(e) => e.to_string(),
                            };
                        }
                        if ui.button(tr!("Carregar A", "Load A", "Cargar A")).clicked() {
                            match crate::library::load_optional::<Sample>("before.json", 16384) {
                                Ok(Some(a)) => {
                                    self.samples = [Some(a), None];
                                    self.note.clear();
                                }
                                _ => {
                                    self.note = tr!(
                                        "Nenhuma medição válida salva.",
                                        "No valid saved run.",
                                        "Sin mediciones guardadas."
                                    )
                                }
                            }
                        }
                    });
                    if !self.note.is_empty() {
                        ui.weak(&self.note);
                    }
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
                    ui.label(format!(
                        "A   {}     B   {}",
                        a.date,
                        b.map_or("—", |s| &s.date)
                    ));
                    table(
                        ui,
                        &[
                            ("CPU (%)", a.cpu, b.map(|s| s.cpu)),
                            ("RAM (GiB)", a.ram, b.map(|s| s.ram)),
                            ("Commit (GiB)", a.commit, b.map(|s| s.commit)),
                        ],
                    );
                    let current = b.unwrap_or(a);
                    let labels = [
                        tr!(
                            "Processador lógico mais ocupado",
                            "Busiest logical CPU",
                            "Procesador lógico más ocupado"
                        ),
                        "GPU 3D".into(),
                        tr!("Disco mais ocupado", "Busiest drive", "Disco más ocupado"),
                    ];
                    for (i, label) in labels.iter().enumerate() {
                        if let Some(value) = current.pressure[i] {
                            let color = if value >= 90. {
                                colors.violet
                            } else {
                                colors.muted
                            };
                            ui.colored_label(color, format!("{label}   ·   {value:.1}%"));
                        }
                    }
                    if current.pressure.iter().flatten().any(|v| *v >= 90.) {
                        tip(
                            ui,
                            tr!(
                                "Possível saturação acima de 90%. Repita a mesma cena e confira o p99 em Quadros.",
                                "Possible saturation above 90%. Repeat the scene and check p99 in Frames.",
                                "Posible saturación por encima de 90%. Repite la escena y comprueba p99."
                            ),
                        );
                    }
                    for line in &current.sensors {
                        ui.label(line);
                    }
                    ui.weak(tr!("Última rodada · médias dos maiores usos por segundo quando disponíveis. NVIDIA e VRAM no fim da coleta.","Last run · mean of busiest counters per second when available. NVIDIA and VRAM at end.","Última ronda · promedio del mayor uso por segundo si está disponible. NVIDIA y VRAM al final."));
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
                            ui.colored_label(colors.accent, format!("{cpu:.1}%"));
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
        println!(
            "Optional counters {:?}, sensor rows {}",
            s.pressure,
            s.sensors.len()
        );
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("apps") && !json.contains("sensors"));
        let loaded: Sample = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.cpu, s.cpu);
        *slot = Some(s);
    }
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let out = crate::ui::test_frame(&ctx, Default::default(), |ui| panel.show(ui));
    assert!(!out.shapes.is_empty());
}
