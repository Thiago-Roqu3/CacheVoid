use crate::{
    T, egui, localized, shell,
    ui::{bold, frame, icon},
};
use std::{
    path::Path,
    thread::JoinHandle,
    time::{Duration, Instant},
};

const READ: &str = r#"
$d = @(Get-Partition -DriveLetter $env:TRTWEAKS_INPUT | Get-Disk)
if ($d.Count -ne 1) { throw 'Ambiguous volume' }
$d = $d[0]
$p = @(Get-PhysicalDisk | Where-Object {
    $_.DeviceId -eq [string]$d.Number -and (
        ($d.UniqueId -and $_.UniqueId -eq $d.UniqueId) -or
        ($d.SerialNumber -and $_.SerialNumber -eq $d.SerialNumber)
    )
})
if ($p.Count -ne 1) { throw 'Unknown backing disk' }
$p = $p[0]
$media = $p.CimInstanceProperties['MediaType'].Value
if ($media -eq 3) { return }
if ($media -ne 4) { throw 'Unknown media' }
$c = $null
try { $c = Get-StorageReliabilityCounter -PhysicalDisk $p } catch {}
$trim = $null
$volume=$null
try {
    $volume=Get-Volume -DriveLetter $env:TRTWEAKS_INPUT
    $fs=$volume.FileSystem
    if ($fs -in 'NTFS','ReFS') {
        $tool=[IO.Path]::Combine([Environment]::SystemDirectory,'fsutil.exe')
        $line= & $tool behavior query DisableDeleteNotify | Where-Object {$_ -match "^$fs\s+DisableDeleteNotify\s*=\s*[01]"} | Select-Object -First 1
        if ($line -match '=\s*([01])') { $trim=($Matches[1] -eq '0') }
    }
} catch {}
@{bus=[string]$p.BusType; firmware=[string]$p.FirmwareVersion; trim=$trim; free=$volume.SizeRemaining; total=$volume.Size; status=$p.CimInstanceProperties['HealthStatus'].Value; temperature=$c.Temperature; wear=$c.Wear} | ConvertTo-Json -Compress
"#;

#[derive(serde::Deserialize)]
struct Health {
    status: u16,
    temperature: Option<i32>,
    wear: Option<u32>,
    bus: String,
    firmware: String,
    trim: Option<bool>,
    free: Option<u64>,
    total: Option<u64>,
}

fn read(letter: char) -> Result<Option<Health>, ()> {
    let json = shell::with_input(READ, &letter.to_string()).map_err(|_| ())?;
    if json.trim().is_empty() {
        return Ok(None); // Rotational drive
    }
    serde_json::from_str(&json).map(Some).map_err(|_| ())
}

#[derive(Default)]
pub struct Panel {
    drive: Option<char>,
    job: Option<JoinHandle<Result<Option<Health>, ()>>>,
    result: Option<(Instant, Result<Option<Health>, ()>)>,
}

fn drive_letter(path: &Path) -> Option<char> {
    match path.to_str()?.as_bytes() {
        [letter, b':', b'\\'] if letter.is_ascii_alphabetic() => {
            Some(letter.to_ascii_uppercase() as char)
        }
        _ => None,
    }
}

impl Panel {
    pub fn show(&mut self, ui: &mut egui::Ui, path: &Path) {
        let colors = crate::ui::palette(ui);
        let Some(letter) = drive_letter(path) else {
            return;
        };
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            self.result = Some((
                Instant::now(),
                self.job.take().unwrap().join().unwrap_or(Err(())),
            ));
        }
        if self.job.is_none()
            && (self.drive != Some(letter)
                || self
                    .result
                    .as_ref()
                    .is_none_or(|(at, _)| at.elapsed() >= Duration::from_secs(60)))
        {
            self.drive = Some(letter);
            self.result = None;
            self.job = Some(std::thread::spawn(move || read(letter)));
        }
        if matches!(self.result, Some((_, Ok(None)))) {
            return;
        }
        frame(colors.card, 10).corner_radius(18.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(T::new("\u{eda2}").font(icon(18.)).color(colors.accent));
                let Some((at, result)) = &self.result else {
                    crate::ui::motion::loading(ui);
                    ui.weak(localized!(
                        "Consultando unidade…",
                        "Checking drive…",
                        "Consultando unidad…"
                    ));
                    ui.ctx().request_repaint_after(Duration::from_millis(150));
                    return;
                };
                ui.ctx()
                    .request_repaint_after(Duration::from_secs(60).saturating_sub(at.elapsed()));
                let Ok(Some(h)) = result else {
                    ui.weak(localized!(
                        "Saúde da unidade indisponível no Windows",
                        "Drive health unavailable in Windows",
                        "Estado de la unidad no disponible en Windows"
                    ));
                    return;
                };
                ui.label(
                    T::new(localized!("Saúde do SSD", "SSD health", "Salud del SSD"))
                        .font(bold(15.)),
                );
                let (color, label) = match h.status {
                    0 => (colors.mint, localized!("Saudável", "Healthy", "Saludable")),
                    1 => (colors.amber, localized!("Atenção", "Warning", "Atención")),
                    2 => (colors.danger, localized!("Crítico", "Unhealthy", "Crítico")),
                    _ => (
                        colors.muted,
                        localized!("Desconhecida", "Unknown", "Desconocida"),
                    ),
                };
                ui.colored_label(color, label);
                if let Some(t) = h.temperature.filter(|t| (1..=150).contains(t)) {
                    ui.label(format!("  ·  {t} °C"));
                }
                if let Some(w) = h.wear.filter(|w| *w <= 100) {
                    ui.label(localized!(
                        "  ·  Desgaste {w}%",
                        "  ·  Wear {w}%",
                        "  ·  Desgaste {w}%"
                    ));
                }
                if h.status != 0 || h.wear.is_some_and(|w| (90..=100).contains(&w)) {
                    ui.colored_label(
                        colors.danger,
                        localized!(
                            "Faça backup e confira o diagnóstico do fabricante.",
                            "Back up and check manufacturer diagnostics.",
                            "Haz copia de seguridad y revisa el diagnóstico del fabricante."
                        ),
                    );
                }
                if ui
                    .button(localized!(
                        "Otimizar unidades",
                        "Optimize drives",
                        "Optimizar unidades"
                    ))
                    .clicked()
                    && let Some(exe) = crate::performance::system_file("dfrgui.exe")
                {
                    let _ = std::process::Command::new(exe).spawn();
                }
                ui.menu_button(localized!("Detalhes", "Details", "Detalles"), |ui| {
                    ui.set_min_width(210.);
                    ui.label(format!("{} · Firmware {}", h.bus, h.firmware));
                    if let Some(on) = h.trim {
                        ui.label(if on {
                            localized!("TRIM permitido", "TRIM allowed", "TRIM permitido")
                        } else {
                            localized!("TRIM desativado", "TRIM disabled", "TRIM desactivado")
                        });
                    }
                    if let (Some(free), Some(total)) = (h.free, h.total) {
                        ui.weak(format!(
                            "{} / {}",
                            crate::amount(free),
                            crate::amount(total)
                        ));
                    }
                });
            });
        });
    }
}

#[test]
#[ignore = "Consulta somente leitura do armazenamento local"]
fn local_ssd_status() {
    for drive in crate::cache::disks().unwrap() {
        let letter = drive_letter(&drive).unwrap();
        match read(letter) {
            Ok(Some(health)) => println!(
                "{letter} SSD {} trim={:?} status={}",
                health.bus, health.trim, health.status
            ),
            Ok(None) => println!("{letter} HDD"),
            Err(()) => println!("{letter} unavailable"),
        }
    }
}

#[test]
fn only_local_drive_roots() {
    assert_eq!(drive_letter(Path::new(r"d:\")), Some('D'));
    for other in [r"C:\Users", r"\\server\share", "", r"1:\"] {
        assert_eq!(drive_letter(Path::new(other)), None);
    }
}
