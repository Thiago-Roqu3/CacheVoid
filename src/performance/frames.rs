use super::*;
use crate::localized as tr;
use std::{io::Read, path::Path, thread::JoinHandle};
mod display;

struct Stats {
    name: String,
    metric: String,
    count: usize,
    fps: f32,
    low: f32,
    p99: f32,
    workload: [Option<f32>; 3],
    samples: display::Samples,
}
fn regression(a: &Stats, b: &Stats) -> bool {
    b.p99 > a.p99 * 1.05 || b.low < a.low * 0.95 || b.fps < a.fps * 0.95
}
fn parse(csv: &str) -> Option<Stats> {
    let mut lines = csv.trim_start_matches('\u{feff}').lines();
    let header = lines.next()?;
    if header.len() > 16384 {
        return None;
    }
    fn field(s: &str) -> &str {
        s.trim().trim_matches('"')
    }
    let names: Vec<_> = header.split(',').map(field).collect();
    // Multiple aliases for the same field are ambiguous. Never combine time bases.
    let col = |aliases: &[&str]| {
        let mut found = names
            .iter()
            .enumerate()
            .filter(|(_, name)| aliases.iter().any(|key| name.eq_ignore_ascii_case(key)));
        let index = found.next().map(|(i, _)| i);
        found.next().is_none().then_some(index)
    };
    // Current PresentMon CSV files include both the Present and app clocks.
    // Keep the original Present metric whenever available, without mixing rows.
    let presents = col(&["MsBetweenPresents"])?;
    let app_time = col(&["FrameTime", "MsBetweenAppStart"])?;
    let time = presents.or(app_time)?;
    let app = col(&["Application"])??;
    let pid = col(&["ProcessID"])?;
    let chain = col(&["SwapChainAddress"])?;
    let frame_type = col(&["FrameType"])?;
    let displayed = col(&["DisplayedTime", "MsDisplayedTime"])?;
    let click = col(&["ClickToPhotonLatency", "MsClickToPhotonLatency"])?;
    let columns = [
        col(&["CPUBusy", "MsCPUBusy"])?,
        col(&["CPUWait", "MsCPUWait"])?,
        col(&["GPUBusy", "MsGPUBusy"])?,
    ];
    let mut samples = display::Samples::default();
    let mut sums = [Some(0.0f64); 3];
    let mut identity = None;
    let mut times = Vec::new();
    let mut fields = Vec::with_capacity(names.len());
    for line in lines.filter(|s| !s.trim().is_empty()) {
        // Reject ambiguous CSV (including quoted embedded separators), never mix streams.
        fields.clear();
        fields.extend(line.split(',').take(names.len() + 1).map(field));
        if fields.len() != names.len() || fields[app].is_empty() || fields[app].len() > 256 {
            return None;
        }
        let key = (
            fields[app],
            pid.map(|i| fields[i]),
            chain.map(|i| fields[i]),
        );
        if *identity.get_or_insert(key) != key {
            return None;
        }
        if samples.record(
            frame_type.map(|i| fields[i]),
            displayed.map(|i| fields[i]),
            click.map(|i| fields[i]),
        ) {
            continue;
        }
        if times.is_empty() && matches!(fields[time], "NA" | "N/A" | "") {
            continue;
        }
        let ms = fields[time].parse::<f64>().ok()?;
        if times.is_empty() && ms == 0. {
            continue;
        }
        if !ms.is_finite() || ms <= 0. || ms > 3600000. {
            return None;
        }
        times.push(ms);
        // Only show complete samples. Missing or invalid optional data must
        // not turn into a zero or invalidate an otherwise valid frame capture.
        for (sum, col) in sums.iter_mut().zip(columns) {
            *sum = sum.and_then(|n| {
                let v = fields[col?].parse::<f64>().ok()?;
                (0.0..=3600000.0).contains(&v).then_some(n + v)
            });
        }
    }
    let count = times.len();
    if count < 100 || samples.mixed_unknown() {
        return None;
    }
    times.sort_unstable_by(f64::total_cmp);
    let slow = count.div_ceil(100);
    let fps = |v: &[f64]| (1000. * v.len() as f64 / v.iter().sum::<f64>()) as f32;
    let result = Stats {
        samples,
        name: identity?.0.into(),
        metric: names[time].into(),
        count,
        fps: fps(&times),
        low: fps(&times[count - slow..]),
        p99: times[(99 * count).div_ceil(100) - 1] as f32,
        workload: sums.map(|s| s.map(|n| (n / count as f64) as f32)),
    };
    (result.fps.is_finite() && result.low.is_finite()).then_some(result)
}
fn read(path: &Path) -> Option<Stats> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    const MAX: u64 = 32 * 1024 * 1024;
    if !path.extension()?.eq_ignore_ascii_case("csv")
        || !cache::disks()
            .ok()?
            .iter()
            .any(|root| path.starts_with(root))
    {
        return None;
    }
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > MAX
    {
        return None;
    }
    let mut csv = String::new();
    if f.take(MAX + 1).read_to_string(&mut csv).ok()? as u64 > MAX {
        return None;
    }
    parse(&csv)
}
#[derive(Default)]
pub(super) struct Frames {
    path: String,
    job: Option<JoinHandle<Option<Stats>>>,
    a: Option<Stats>,
    b: Option<Stats>,
    error: bool,
}
impl Frames {
    #[cfg(test)]
    pub(super) fn demo(&mut self) {
        let sample = |ms: f32, busy: f32| {
            let mut csv = String::from(
                "Application,FrameType,FrameTime,DisplayedTime,CPUBusy,CPUWait,GPUBusy\n",
            );
            for i in 0..500 {
                let t = if i % 40 == 0 { ms + 4. } else { ms };
                let half = t / 2.;
                csv.push_str(&format!("Demo.exe,Application,{t},{half},5,{},{busy}\nDemo.exe,AMD FSR-FG,0,{half},NA,NA,NA\n",t-5.));
            }
            Some(parse(&csv).unwrap())
        };
        self.a = sample(15., 14.);
        self.b = sample(14., 13.);
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            let result = self.job.take().unwrap().join().ok().flatten();
            self.error = true;
            if let Some(s) = result {
                if let Some(a) = &self.a {
                    if a.name.eq_ignore_ascii_case(&s.name)
                        && a.metric.eq_ignore_ascii_case(&s.metric)
                    {
                        self.b = Some(s);
                        self.error = false;
                    }
                } else {
                    self.a = Some(s);
                    self.error = false;
                }
            }
        }
        card(
            ui,
            &tr!("Tempo de quadro", "Frame time", "Tiempo de cuadro"),
            |ui| {
                ui.label(tr!("Importe dois CSVs do PresentMon, um por vez. Use a mesma cena, resolução, duração e jogo. Um processo e uma cadeia de apresentação por arquivo.","Import two PresentMon CSVs, one at a time. Use the same scene, resolution, duration and game. One process and swap chain per file.","Importa dos CSV de PresentMon, uno por vez. Usa la misma escena, resolución, duración y juego. Un proceso y una cadena de presentación por archivo."));
                ui.weak(
                    "Application   ·   MsBetweenPresents / FrameTime / MsBetweenAppStart   ·   UTF-8   ·   ≤ 32 MiB",
                );
                if self.job.is_some() {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    ui.colored_label(
                        colors.accent,
                        tr!("Calculando…", "Calculating…", "Calculando…"),
                    );
                } else {
                    if let Some(p) =
                        ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()))
                    {
                        self.path = p.display().to_string();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.path)
                            .desired_width(f32::INFINITY)
                            .hint_text(tr!(
                                "Arraste um CSV ou cole o caminho",
                                "Drop a CSV or paste its path",
                                "Arrastra un CSV o pega su ruta"
                            )),
                    );
                    ui.horizontal_wrapped(|ui| {
                        let slot = if self.a.is_none() { "A" } else { "B" };
                        if ui
                            .add_enabled(
                                !self.path.trim().is_empty(),
                                crate::ui::button(
                                    &tr!("Importar {slot}", "Import {slot}", "Importar {slot}"),
                                    true,
                                ),
                            )
                            .clicked()
                        {
                            let path = PathBuf::from(self.path.trim().trim_matches('"'));
                            self.job = Some(std::thread::spawn(move || read(&path)));
                            self.path.clear();
                            self.error = false;
                            ui.ctx().request_repaint();
                        }
                        if self.a.is_some()
                            && self.job.is_none()
                            && ui.button(tr!("Recomeçar", "Reset", "Reiniciar")).clicked()
                        {
                            *self = Self::default();
                        }
                    });
                }
                if self.error {
                    tip(
                        ui,
                        tr!(
                            "Arquivo incompatível. Confira o formato, o jogo, a métrica e o mínimo de 100 quadros.",
                            "Incompatible file. Check format, game, metric and minimum of 100 frames.",
                            "Archivo incompatible. Revisa formato, juego, métrica y mínimo de 100 cuadros."
                        ),
                    );
                }
                if let Some(a) = &self.a {
                    let b = self.b.as_ref();
                    ui.label(format!(
                        "{}   ·   {}   ·   A {}   B {}",
                        a.name,
                        a.metric,
                        a.count,
                        b.map_or("—".into(), |s| s.count.to_string())
                    ));
                    a.samples.show(ui, "A");
                    if let Some(b) = b {
                        b.samples.show(ui, "B");
                    }
                    ui.weak(tr!("A tabela usa a métrica do CSV, sem linhas identificadas como geradas ou repetidas. FPS exibido usa apenas DisplayedTime válido.","The table uses the CSV time metric, excluding identified generated or repeated rows. Displayed FPS uses valid DisplayedTime only.","La tabla usa la métrica del CSV, sin filas identificadas como generadas o repetidas. FPS mostrados usa solo DisplayedTime válido."));
                    table(
                        ui,
                        &[
                            ("FPS", a.fps, b.map(|s| s.fps)),
                            ("1% low", a.low, b.map(|s| s.low)),
                            ("p99 (ms)", a.p99, b.map(|s| s.p99)),
                        ],
                    );
                    for (i, key) in ["CPUBusy", "CPUWait", "GPUBusy"].iter().enumerate() {
                        let left = a.workload[i];
                        let right = b.and_then(|s| s.workload[i]);
                        if left.is_some() || right.is_some() {
                            let show = |v: Option<f32>| {
                                v.map_or_else(|| "—".into(), |n| format!("{n:.2} ms"))
                            };
                            ui.label(format!("{key}    A {}    B {}", show(left), show(right)));
                        }
                    }
                    if a.workload.iter().any(Option::is_some)
                        || b.is_some_and(|s| s.workload.iter().any(Option::is_some))
                    {
                        ui.weak(tr!("Médias por quadro. CPU e GPU podem trabalhar em paralelo. Evite somar estes tempos.","Per-frame means. CPU and GPU may work concurrently. Do not add these times.","Promedios por cuadro. CPU y GPU pueden trabajar en paralelo. Evita sumar estos tiempos."));
                    }
                    let current = b.unwrap_or(a);
                    if let Some(ms) = current.workload[2] {
                        if ms * current.fps >= 900. {
                            ui.weak(tr!("GPU ocupada por boa parte do intervalo médio. Compare nativo e upscaling em Qualidade na mesma cena.","GPU busy for much of the mean interval. Compare native and Quality upscaling in the same scene.","GPU ocupada gran parte del intervalo medio. Compara nativo y escalado en Calidad en la misma escena."));
                        } else {
                            ui.weak(tr!("Confira o limite de FPS, a sincronização e as esperas de CPU antes de reduzir a resolução.","Check FPS caps, sync and CPU waits before lowering resolution.","Revisa límites de FPS, sincronización y esperas de CPU antes de bajar la resolución."));
                        }
                    }
                    if let Some(b) = b
                        && !a.samples.compatible(&b.samples)
                    {
                        tip(
                            ui,
                            tr!(
                                "Tipos de quadro diferentes. Repita com a mesma configuração de geração antes de concluir.",
                                "Frame types differ. Repeat with matching frame generation settings before drawing conclusions.",
                                "Los tipos de fotogramas difieren. Repite con la misma configuración de generación antes de concluir."
                            ),
                        );
                    } else if let Some(b) = b
                        && regression(a, b)
                    {
                        tip(
                            ui,
                            tr!(
                                "Possível regressão acima de 5% no FPS, 1% low ou p99. Repita antes de reverter um driver.",
                                "Possible regression over 5% in FPS, 1% low or p99. Repeat before rolling back a driver.",
                                "Posible regresión superior al 5% en FPS, 1% low o p99. Repite antes de revertir."
                            ),
                        );
                    }
                    ui.weak(tr!("1% low usa o tempo médio do 1% mais lento. Menor p99 indica menos demora na ponta lenta. Repita para avaliar variação.","1% low uses mean time of the slowest 1%. Lower p99 means shorter tail latency. Repeat to check variation.","1% low usa el tiempo medio del 1% más lento. Menor p99 indica menos demora. Repite para evaluar variación."));
                }
            },
        );
    }
}
#[test]
fn presentmon_dual_clock_prefers_present_and_never_switches_mid_stream() {
    let header = "Application,FrameType,MsBetweenPresents,MsBetweenAppStart,MsGPUBusy\n";
    let data = format!("{header}{}", "game,Application,10,12,7\n".repeat(100));
    let s = parse(&data).unwrap();
    assert_eq!(s.metric, "MsBetweenPresents");
    assert_eq!(s.fps, 100.);
    assert_eq!(s.workload[2], Some(7.));
    assert!(parse(&format!("{data}game,Application,NA,12,7")).is_none());
    assert!(parse(&data.replace("MsGPUBusy", "MsBetweenPresents")).is_none());
}
#[test]
fn frame_stats_and_validation() {
    let header = "Application,ProcessID,SwapChainAddress,MsBetweenPresents\n";
    let data = format!("{header}{}game,1,x,50", "game,1,x,10\n".repeat(99));
    let s = parse(&data).unwrap();
    assert_eq!((s.count, s.p99, s.low), (100, 10., 20.));
    assert!((s.fps - 96.15385).abs() < 0.001);
    for bad in [
        "game,1,x,NaN",
        "game,2,x,10",
        "game,1,y,10",
        "game,1,x,-2",
        "other,1,x,10",
    ] {
        assert!(parse(&format!("{data}\n{bad}")).is_none());
    }
    assert!(parse(header).is_none());
}

#[test]
fn import_presentmon_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jogo.csv");
    std::fs::write(
        &path,
        format!(
            "\u{feff}Application,FrameTime\r\n{}",
            "\"game.exe\",8\r\n".repeat(150)
        ),
    )
    .unwrap();
    let stats = read(&path).unwrap();
    assert_eq!(stats.name, "game.exe");
    assert_eq!(stats.fps, 125.);
    assert!(!regression(&stats, &stats));
    let worse = Stats {
        samples: Default::default(),
        p99: 20.,
        workload: [None; 3],
        name: String::new(),
        metric: String::new(),
        count: 150,
        low: 125.,
        fps: 125.,
    };
    assert!(regression(&stats, &worse));
    assert!(
        parse(&format!(
            "Application,FrameTime,FrameTime\n{}",
            "game.exe,10,8\n".repeat(100)
        ))
        .is_none()
    );
}
#[test]
fn workload_uses_complete_samples_only() {
    let header = "Application,FrameTime,MsCPUBusy,MsCPUWait,MsGPUBusy\n";
    let data = format!("{header}{}game,10,6,NA,8", "game,10,6,1,8\n".repeat(99));
    assert_eq!(parse(&data).unwrap().workload, [Some(6.), None, Some(8.)]);
    assert!(parse(&data.replace("MsGPUBusy", "mscpubusy")).is_none());
    assert_eq!(
        parse(&data.replace(",8", ",NaN")).unwrap().workload[2],
        None
    );
}
