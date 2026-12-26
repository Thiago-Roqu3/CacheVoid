use crate::{
    egui, localized,
    performance::system_file,
    ui::{CYAN, button},
};
use std::{io, os::windows::process::CommandExt, process::Command, thread::JoinHandle};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

type Trio = [&'static str; 3];
fn tr(s: Trio) -> &'static str {
    s[usize::from(crate::l10n::language().min(2))]
}
struct Report(Trio, &'static str, &'static [&'static str]);
const REPORTS: &[Report] = &[
    Report(
        ["Plano de energia", "Power plan", "Plan de energía"],
        "powercfg.exe",
        &["/getactivescheme"],
    ),
    Report(
        ["Processos por RAM", "Processes by RAM", "Procesos por RAM"],
        "tasklist.exe",
        &["/fo", "csv", "/nh"],
    ),
    Report(
        ["Hardware e BIOS", "Hardware and BIOS", "Hardware y BIOS"],
        "systeminfo.exe",
        &[],
    ),
    Report(
        [
            "Drivers instalados",
            "Installed drivers",
            "Controladores instalados",
        ],
        "driverquery.exe",
        &[],
    ),
    Report(
        ["Serviços ativos", "Running services", "Servicios activos"],
        "sc.exe",
        &["query", "type=", "service", "state=", "active"],
    ),
    Report(
        ["Adaptadores e DNS", "Adapters and DNS", "Adaptadores y DNS"],
        "ipconfig.exe",
        &["/all"],
    ),
    Report(
        [
            "TRIM • administrador",
            "TRIM • admin",
            "TRIM • administrador",
        ],
        "fsutil.exe",
        &["behavior", "query", "DisableDeleteNotify"],
    ),
    Report(
        [
            "Imagem do Windows • administrador",
            "Windows image • admin",
            "Imagen Windows • administrador",
        ],
        "Dism.exe",
        &["/Online", "/Cleanup-Image", "/CheckHealth"],
    ),
    Report(
        [
            "Integridade • administrador",
            "Integrity • admin",
            "Integridad • administrador",
        ],
        "sfc.exe",
        &["/verifyonly"],
    ),
    Report(
        [
            "Ping • Cloudflare 1.1.1.1",
            "Ping • Cloudflare 1.1.1.1",
            "Ping • Cloudflare 1.1.1.1",
        ],
        "ping.exe",
        &["-n", "5", "-w", "1200", "1.1.1.1"],
    ),
    Report(
        [
            "Ping • Google 8.8.8.8",
            "Ping • Google 8.8.8.8",
            "Ping • Google 8.8.8.8",
        ],
        "ping.exe",
        &["-n", "5", "-w", "1200", "8.8.8.8"],
    ),
];
const PANELS: &[(Trio, &str)] = &[
    (
        ["Modo de Jogo", "Game Mode", "Modo Juego"],
        "ms-settings:gaming-gamemode",
    ),
    (
        ["GPU por jogo", "GPU per game", "GPU por juego"],
        "ms-settings:display-advancedgraphics",
    ),
    (
        ["Taxa de atualização", "Refresh rate", "Frecuencia"],
        "ms-settings:display-advanced",
    ),
    (
        ["Capturas", "Captures", "Capturas"],
        "ms-settings:gaming-gamedvr",
    ),
    (["Mouse", "Mouse", "Ratón"], "ms-settings:mousetouchpad"),
    (
        ["Acessibilidade", "Accessibility", "Accesibilidad"],
        "ms-settings:easeofaccess-keyboard",
    ),
    (
        [
            "Aplicativos instalados",
            "Installed apps",
            "Aplicaciones instaladas",
        ],
        "ms-settings:appsfeatures",
    ),
    (
        ["Atualizar apps", "Update apps", "Actualizar apps"],
        "ms-windows-store://downloadsandupdates",
    ),
    (
        [
            "Componentes opcionais",
            "Optional features",
            "Características opcionales",
        ],
        "ms-settings:optionalfeatures",
    ),
    (
        [
            "Drivers opcionais",
            "Optional drivers",
            "Controladores opcionales",
        ],
        "ms-settings:windowsupdate-optionalupdates",
    ),
    (
        ["Windows Update", "Windows Update", "Windows Update"],
        "ms-settings:windowsupdate",
    ),
    (
        [
            "Otimização de Entrega",
            "Delivery Optimization",
            "Optimización de distribución",
        ],
        "ms-settings:delivery-optimization",
    ),
    (
        ["Rede e DNS", "Network and DNS", "Red y DNS"],
        "ms-settings:network-status",
    ),
    (
        ["Privacidade", "Privacy", "Privacidad"],
        "ms-settings:privacy-feedback",
    ),
    (
        ["Sincronização", "Sync", "Sincronización"],
        "ms-settings:clipboard",
    ),
    (
        ["Armazenamento", "Storage", "Almacenamiento"],
        "ms-settings:storagesense",
    ),
    (
        [
            "Discos e volumes",
            "Disks and volumes",
            "Discos y volúmenes",
        ],
        "ms-settings:disksandvolumes",
    ),
    (
        ["Otimizar unidades", "Optimize drives", "Optimizar unidades"],
        "dfrgui.exe",
    ),
    (["Serviços", "Services", "Servicios"], "services.msc"),
    (["Hardware", "Hardware", "Hardware"], "devmgmt.msc"),
    (
        [
            "Monitor de recursos",
            "Resource Monitor",
            "Monitor de recursos",
        ],
        "resmon.exe",
    ),
    (
        [
            "Diagnóstico DirectX",
            "DirectX diagnostics",
            "Diagnóstico DirectX",
        ],
        "dxdiag.exe",
    ),
    (
        ["Planos de energia", "Power plans", "Planes de energía"],
        "powercfg.cpl",
    ),
    (
        ["Recuperação", "Recovery", "Recuperación"],
        "ms-settings:recovery",
    ),
    (
        [
            "Proteção do sistema",
            "System protection",
            "Protección del sistema",
        ],
        "SystemPropertiesProtection.exe",
    ),
];
fn open(target: &str) -> bool {
    let path = if target.starts_with("ms-") {
        target.into()
    } else if let Some(p) = system_file(target) {
        p.to_string_lossy().into_owned()
    } else {
        return false;
    };
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}
fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[255, 254]) || bytes.get(1) == Some(&0) {
        return String::from_utf16_lossy(
            &bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        );
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.into();
    }
    let mut buf = vec![0u16; bytes.len()];
    let n = unsafe {
        windows_sys::Win32::Globalization::MultiByteToWideChar(
            1,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    String::from_utf16_lossy(&buf[..n as usize])
}
fn memory(line: &str) -> u64 {
    line.rsplit("\",\"")
        .next()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}
fn report(r: &Report) -> io::Result<String> {
    let path = system_file(r.1).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let out = Command::new(path)
        .args(r.2)
        .creation_flags(0x08000000)
        .output()?;
    let mut msg = decode(&out.stdout);
    msg.push_str(&decode(&out.stderr));
    if !out.status.success() {
        return Err(io::Error::other(format!("{} • {msg}", out.status)));
    }
    if r.1 == "tasklist.exe" {
        let mut lines: Vec<_> = msg.lines().collect();
        lines.sort_by_cached_key(|l| std::cmp::Reverse(memory(l)));
        msg = lines.into_iter().take(30).collect::<Vec<_>>().join("\n")
    }
    Ok(msg)
}
#[derive(Default)]
pub struct Diagnostics {
    job: Option<JoinHandle<io::Result<String>>>,
    text: String,
    filter: String,
    title: String,
    pending: Option<usize>,
    files: [String; 2],
    results: [String; 2],
    bench: Option<(usize, JoinHandle<io::Result<String>>)>,
}
impl Diagnostics {
    fn poll(&mut self, ui: &egui::Ui) {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.text = self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Erro")))
                .unwrap_or_else(|e| e.to_string());
        }
        if self.job.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll(ui);
        ui.label(localized!("Consultas locais, exceto ping e teste DNS. Os relatórios podem conter dados pessoais. SFC e DISM aqui apenas verificam.","Local queries except ping and DNS tests. Reports may contain personal data. SFC and DISM only check here.","Consultas locales salvo ping y DNS. Los informes pueden contener datos personales. SFC y DISM solo verifican."));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.job.is_none(),
                    button("DNS • example.com → 1.1.1.1 / 8.8.8.8 / 9.9.9.9", false),
                )
                .clicked()
            {
                self.title = localized!("DNS • mediana", "DNS • median", "DNS • mediana");
                self.filter.clear();
                self.text.clear();
                self.job = Some(std::thread::spawn(dns_benchmark));
            }
            for r in REPORTS {
                if ui
                    .add_enabled(self.job.is_none(), button(tr(r.0), false))
                    .on_hover_text(format!("{} {}", r.1, r.2.join(" ")))
                    .clicked()
                {
                    self.title = tr(r.0).into();
                    self.text.clear();
                    self.filter.clear();
                    self.job = Some(std::thread::spawn(move || report(r)));
                }
            }
        });
        self.result(ui);
    }
    fn result(&mut self, ui: &mut egui::Ui) {
        ui.colored_label(CYAN, &self.title);
        if self.job.is_some() {
            ui.spinner();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
        if !self.text.is_empty() {
            ui.horizontal(|ui| {
                ui.label(localized!("Filtro", "Filter", "Filtro"));
                ui.text_edit_singleline(&mut self.filter);
                if ui.button("×").clicked() {
                    self.text.clear();
                    self.title.clear()
                }
            });
            let q = self.filter.to_lowercase();
            egui::ScrollArea::both()
                .id_salt("report")
                .max_height(270.)
                .show(ui, |ui| {
                    for l in self
                        .text
                        .lines()
                        .filter(|l| q.is_empty() || l.to_lowercase().contains(&q))
                    {
                        ui.monospace(l);
                    }
                });
        }
    }
    pub fn panels(&mut self, ui: &mut egui::Ui) {
        ui.label(localized!("Abra o painel do Windows para revisar e aplicar. Alterações externas não entram no backup do CacheVoid.","Changes in Windows panels are not backed up by CacheVoid.","Los cambios en Windows no se guardan en CacheVoid."));
        ui.horizontal_wrapped(|ui| {
            for (label, target) in PANELS {
                if ui.add(button(tr(*label), false)).clicked() {
                    self.title = if open(target) {
                        String::new()
                    } else {
                        crate::l10n::t("Não foi possível abrir o painel do Windows.").into()
                    };
                }
            }
        });
        ui.label(&self.title);
    }
}

fn metrics(csv: &str) -> io::Result<String> {
    let mut rows = csv.lines();
    let headers = rows
        .next()
        .unwrap_or("")
        .trim_start_matches('\u{feff}')
        .split(',')
        .map(|s| s.trim_matches('"'))
        .collect::<Vec<_>>();
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let idx = col("MsBetweenPresents")
        .or_else(|| col("FrameTime"))
        .ok_or_else(|| io::Error::other("MsBetweenPresents / FrameTime ?"))?;
    let mut frames = vec![];
    let mut source = None;
    for line in rows {
        if line.trim().is_empty() {
            continue;
        }
        let fields = line
            .split(',')
            .map(|s| s.trim_matches('"'))
            .collect::<Vec<_>>();
        let id = [
            col("Application"),
            col("ProcessID"),
            col("SwapChainAddress"),
        ]
        .map(|i| i.and_then(|n| fields.get(n).copied()));
        if source.replace(id).is_some_and(|v| v != id) {
            return Err(io::Error::other("1 CSV = 1 processo / swap chain"));
        }
        if let Some(time) = fields
            .get(idx)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.)
        {
            frames.push(time)
        }
    }
    let n = frames.len();
    if n < 1000 {
        return Err(io::Error::other("Mínimo 1000 frames"));
    }
    frames.sort_unstable_by(|a, b| b.total_cmp(a));
    let fps = |count: usize| 1000. * count as f64 / frames[..count].iter().sum::<f64>();
    Ok(format!(
        "{n} frames • {:.1} FPS • 1% low {:.1} • 0.1% low {:.1}",
        fps(n),
        fps(n.div_ceil(100)),
        fps(n.div_ceil(1000))
    ))
}
fn benchmark(path: String) -> io::Result<String> {
    use std::io::Read;
    let p = std::path::Path::new(path.trim().trim_matches('"'));
    if !matches!(p.components().next(),Some(std::path::Component::Prefix(c)) if matches!(c.kind(),std::path::Prefix::Disk(_)))
        || !p.is_absolute()
        || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        || !crate::cache::checked(p)?.is_file()
    {
        return Err(io::Error::other("CSV local ?"));
    }
    let mut input = String::new();
    std::fs::File::open(p)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_string(&mut input)?;
    if input.len() > 32 * 1024 * 1024 {
        return Err(io::Error::other("CSV > 32 MiB"));
    }
    metrics(&input)
}
impl Diagnostics {
    pub fn fps(&mut self, ui: &mut egui::Ui) {
        ui.label(localized!("Compare duas capturas PresentMon da mesma cena. Informe caminhos locais para CSV com FrameTime ou MsBetweenPresents em ms, um processo e pelo menos 1000 quadros.","Compare two PresentMon CSVs of the same scene. Enter local paths, one process and at least 1000 frames per file.","Compara dos CSV de PresentMon de la misma escena. Rutas locales, un proceso y al menos 1000 fotogramas."));
        if self.bench.as_ref().is_some_and(|(_, j)| j.is_finished()) {
            let (i, j) = self.bench.take().unwrap();
            self.results[i] = j
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Erro")))
                .unwrap_or_else(|e| e.to_string());
        }
        for i in 0..2 {
            ui.horizontal(|ui| {
                ui.label(if i == 0 { "A" } else { "B" });
                if ui
                    .add_enabled(
                        self.bench.is_none(),
                        egui::TextEdit::singleline(&mut self.files[i]).desired_width(350.),
                    )
                    .changed()
                {
                    self.results[i].clear()
                }
                if ui
                    .add_enabled(
                        self.bench.is_none(),
                        button(crate::l10n::t("Analisar"), true),
                    )
                    .clicked()
                {
                    let path = self.files[i].clone();
                    self.bench = Some((i, std::thread::spawn(move || benchmark(path))))
                }
            });
            ui.colored_label(CYAN, &self.results[i]);
        }
        if self.bench.is_some() {
            ui.spinner();
        }
    }
}
#[test]
fn compare_frames() {
    let data = format!("ProcessID,FrameTime\n{}", "7,10\n".repeat(1000));
    assert!(metrics(&data).unwrap().contains("100.0 FPS"));
    assert!(metrics(&(data + "8,15\n")).is_err());
    assert!(metrics("FrameTime\n0\n").is_err());
    assert_eq!(memory(r#""proc","1","2","43,012 K""#), 43012);
}
#[test]
fn query_power() {
    assert!(!report(&REPORTS[0]).unwrap().is_empty());
}
fn dns_benchmark() -> io::Result<String> {
    use std::{ptr::null_mut, time::Instant};
    use windows_sys::Win32::NetworkManagement::Dns::*;
    let mut lines = Vec::new();
    for ip in [[1, 1, 1, 1], [8, 8, 8, 8], [9, 9, 9, 9]] {
        let mut server = IP4_ARRAY {
            AddrCount: 1,
            AddrArray: [u32::from_ne_bytes(ip)],
        };
        let mut times = Vec::new();
        for _ in 0..3 {
            let mut ans = null_mut();
            let start = Instant::now();
            let status = unsafe {
                DnsQuery_W(
                    windows_sys::w!("example.com."),
                    DNS_TYPE_A,
                    DNS_QUERY_WIRE_ONLY | DNS_QUERY_NO_HOSTS_FILE,
                    (&mut server as *mut IP4_ARRAY).cast(),
                    &mut ans,
                    null_mut(),
                )
            };
            if !ans.is_null() {
                if status == 0 {
                    times.push(start.elapsed().as_millis());
                }
                unsafe { DnsFree(ans.cast(), DnsFreeRecordList) };
            }
        }
        times.sort_unstable();
        let median = match &times[..] {
            [a, b] => Some((a + b) / 2),
            [] => None,
            _ => Some(times[times.len() / 2]),
        };
        lines.push(format!(
            "{} • {}/3 • {} ms",
            std::net::Ipv4Addr::from(ip),
            times.len(),
            median.map_or_else(|| "—".into(), |v| v.to_string())
        ));
    }
    Ok(lines.join("\n"))
}
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
struct Change {
    old: String,
    new: String,
}
#[derive(PartialEq)]
struct Plans {
    current: String,
    choices: Vec<(String, String)>,
    undo: Option<Change>,
}
fn guid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
fn parse_plans(list: &str, active: &str) -> io::Result<Plans> {
    let current = active
        .split_whitespace()
        .find(|s| guid(s))
        .ok_or_else(|| io::Error::other("GUID ?"))?
        .to_lowercase();
    let choices: Vec<_> = list
        .lines()
        .filter_map(|line| {
            let id = line.split_whitespace().find(|s| guid(s))?;
            let label = line.split_once(id)?.1.trim_end_matches('*').trim();
            Some((id.to_lowercase(), label.to_owned()))
        })
        .collect();
    if !choices.iter().any(|(id, _)| id == &current) {
        return Err(io::Error::other("Plano indisponível"));
    }
    Ok(Plans {
        current,
        choices,
        undo: None,
    })
}
fn plans() -> io::Result<Plans> {
    let list = report(&Report([""; 3], "powercfg.exe", &["/list"]))?;
    let mut state = parse_plans(&list, &report(&REPORTS[0])?)?;
    state.undo = crate::library::load("power-backup.json")?;
    Ok(state)
}
fn apply_plan(view: &Plans, dest: &str) -> io::Result<()> {
    use crate::library;
    use std::os::windows::fs::OpenOptionsExt;
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(library::data("power.lock")?)?;
    if !guid(dest) || !view.choices.iter().any(|(id, _)| id == dest) || &plans()? != view {
        return Err(io::Error::other("Revisão desatualizada"));
    }
    let restoring = if let Some(b) = &view.undo {
        if b.old != dest || (view.current != b.new && view.current != b.old) {
            return Err(io::Error::other("Plano alterado externamente"));
        }
        true
    } else {
        library::save(
            "power-backup.json",
            &Change {
                old: view.current.clone(),
                new: dest.into(),
            },
        )?;
        false
    };
    if view.current != dest {
        let output = Command::new(system_file("powercfg.exe").ok_or(io::ErrorKind::NotFound)?)
            .args(["/setactive", dest])
            .creation_flags(0x08000000)
            .output()?;
        if !output.status.success() || plans()?.current != dest {
            return Err(io::Error::other("Falha ao verificar plano"));
        }
    }
    if restoring {
        std::fs::remove_file(library::data("power-backup.json")?)?;
    }
    Ok(())
}
#[derive(Default)]
pub struct Energy {
    state: Option<Plans>,
    pending: Option<String>,
    msg: String,
}
impl Energy {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.label(localized!("Use um plano já instalado. Maior desempenho pode aumentar temperatura, consumo e ruído. Restaure antes de trocar novamente.","Use an installed plan. Higher performance may raise temperature, energy use and noise. Restore before switching again.","Usa un plan instalado. Mayor rendimiento puede aumentar temperatura, consumo y ruido. Restaura antes de cambiar otra vez."));
        if ui
            .button(localized!(
                "Consultar planos",
                "Read plans",
                "Consultar planes"
            ))
            .clicked()
        {
            self.pending = None;
            self.msg.clear();
            self.state = match plans() {
                Ok(p) => Some(p),
                Err(e) => {
                    self.msg = e.to_string();
                    None
                }
            };
        }
        let mut done = false;
        if let Some(state) = &self.state {
            for (id, label) in &state.choices {
                ui.horizontal_wrapped(|ui| {
                    if id == &state.current {
                        ui.colored_label(CYAN, "●");
                    }
                    ui.label(label).on_hover_text(id);
                    let action = if let Some(b) = &state.undo {
                        if &b.old != id {
                            return;
                        }
                        localized!("Restaurar", "Restore", "Restaurar")
                    } else if id != &state.current {
                        localized!("Selecionar", "Select", "Elegir")
                    } else {
                        return;
                    };
                    if ui.button(action).clicked() {
                        self.pending = Some(id.clone());
                    }
                });
            }
            if let Some(id) = &self.pending {
                ui.label(format!("{} → {}", state.current, id));
                if ui
                    .add(button(
                        &localized!("Confirmar plano", "Confirm plan", "Confirmar plan"),
                        true,
                    ))
                    .clicked()
                {
                    self.msg = match apply_plan(state, id) {
                        Ok(()) => {
                            localized!("Plano verificado", "Plan verified", "Plan verificado")
                        }
                        Err(e) => e.to_string(),
                    };
                    done = true;
                }
                if ui.button(crate::l10n::t("Cancelar")).clicked() {
                    self.pending = None
                }
            }
        }
        if done {
            self.pending = None;
            self.state = plans().ok()
        }
        ui.label(&self.msg);
    }
}
#[test]
fn validate_power_ids() {
    assert!(!guid("/setactive"));
    assert!(!guid("00000000-0000-0000-0000-00000000000z"));
    let id = "00000000-0000-0000-0000-000000000000";
    let list = format!("GUID: {id} (custom) *");
    let state = parse_plans(&list, id).unwrap();
    assert_eq!(state.choices[0].1, "(custom)");
    assert_eq!(state.current, id);
    assert!(plans().is_ok());
}
const MAINTENANCE: &[Report] = &[
    Report(
        ["Limpar cache DNS", "Flush DNS cache", "Vaciar caché DNS"],
        "ipconfig.exe",
        &["/flushdns"],
    ),
    Report(
        [
            "Reparar imagem do Windows",
            "Repair Windows image",
            "Reparar imagen de Windows",
        ],
        "Dism.exe",
        &["/Online", "/Cleanup-Image", "/RestoreHealth"],
    ),
    Report(
        [
            "Reparar arquivos do sistema",
            "Repair system files",
            "Reparar archivos del sistema",
        ],
        "sfc.exe",
        &["/scannow"],
    ),
];
impl Diagnostics {
    pub fn maintenance(&mut self, ui: &mut egui::Ui) {
        self.poll(ui);
        ui.label(localized!("Execute reparos apenas em caso de falhas. SFC e DISM exigem administrador, podem alterar arquivos protegidos e levar vários minutos. DISM pode baixar arquivos. Sem reversão pelo CacheVoid. Aguarde a conclusão.","Use repairs for faults only. SFC and DISM require admin, may change protected files and take several minutes. DISM may download files. No undo in CacheVoid. Wait for completion.","Repara solo ante fallos. SFC y DISM requieren administrador, pueden cambiar archivos protegidos y tardar varios minutos. DISM puede descargar archivos. Sin reversión en CacheVoid. Espera al final."));
        for (i, r) in MAINTENANCE.iter().enumerate() {
            if ui
                .add_enabled(self.job.is_none(), button(tr(r.0), false))
                .clicked()
            {
                self.pending = Some(i)
            }
        }
        if let Some(index) = self.pending {
            let r = &MAINTENANCE[index];
            ui.monospace(format!("{} {}", r.1, r.2.join(" ")));
            if ui
                .add_enabled(
                    self.job.is_none(),
                    button(
                        &localized!(
                            "Confirmar execução",
                            "Confirm execution",
                            "Confirmar ejecución"
                        ),
                        true,
                    ),
                )
                .clicked()
            {
                self.title = tr(r.0).into();
                self.pending = None;
                self.text.clear();
                self.filter.clear();
                self.job = Some(std::thread::spawn(move || report(r)));
            }
            if ui.button(crate::l10n::t("Cancelar")).clicked() {
                self.pending = None;
            }
        }
        self.result(ui)
    }
}
#[test]
fn fixed_commands_use_system_files() {
    for r in REPORTS.iter().chain(MAINTENANCE) {
        assert!(system_file(r.1).unwrap().is_file(), "{}", r.1);
    }
}
