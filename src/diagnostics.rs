use crate::{egui, localized, performance::system_file, ui::button};
use std::{io, os::windows::process::CommandExt, process::Command, thread::JoinHandle};

type Trio = [&'static str; 3];
fn tr(s: Trio) -> &'static str {
    s[usize::from(crate::l10n::language().min(2))]
}
struct Report(Trio, &'static str, &'static [&'static str]);
#[cfg(test)]
const REPORTS: &[Report] = &[Report(
    ["Plano de energia", "Power plan", "Plan de energía"],
    "powercfg.exe",
    &["/getactivescheme"],
)];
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
const POWERSHELL: &str = r"WindowsPowerShell\v1.0\powershell.exe";
const RESTORE_POINT: &str = r#"
$name='TR Tweaks '+[guid]::NewGuid().ToString('N').Substring(0,8)
Checkpoint-Computer -Description $name -RestorePointType MODIFY_SETTINGS -WarningAction Stop
$point=Get-ComputerRestorePoint | Where-Object { $_.Description -eq $name } | Select-Object -First 1
if (!$point -or !$point.SequenceNumber) { throw 'Windows System Restore / TR Tweaks' }
[Console]::Write($name+' #'+$point.SequenceNumber)
"#;

// Only fixed, compiled-in maintenance operations may cross the UAC boundary.
const ANALYZE: &str = r#"
$letter=[IO.Path]::GetPathRoot([Environment]::SystemDirectory)[0]
Optimize-Volume -DriveLetter $letter -Analyze -Verbose -ErrorAction Stop 4>&1 | Out-String
"#;
const RETRIM: &str = r#"
$letter=[IO.Path]::GetPathRoot([Environment]::SystemDirectory)[0]
$volume=Get-Volume -DriveLetter $letter -ErrorAction Stop
if ($volume.DriveType -ne 'Fixed' -or $volume.FileSystem -notin @('NTFS','ReFS') -or $volume.HealthStatus -ne 'Healthy') { throw 'Volume incompatível' }
$disk=@(Get-Partition -DriveLetter $letter -ErrorAction Stop | Get-Disk -ErrorAction Stop)
if ($disk.Count -ne 1 -or $disk[0].IsReadOnly -or !$disk[0].UniqueId) { throw 'Disco incompatível' }
$media=@(Get-PhysicalDisk -ErrorAction Stop | Where-Object { $_.UniqueId -eq $disk[0].UniqueId })
if ($media.Count -ne 1 -or $media[0].MediaType -ne 'SSD' -or $media[0].HealthStatus -ne 'Healthy') { throw 'SSD não confirmado' }
Optimize-Volume -DriveLetter $letter -ReTrim -Verbose -ErrorAction Stop 4>&1 | Out-String
"#;
const DELIVERY: &str = r#"
if (@(Get-DeliveryOptimizationStatus -ErrorAction Stop | Where-Object { $_.Status -in @('Downloading','Caching') }).Count) { throw 'Download ativo. Tente depois.' }
Delete-DeliveryOptimizationCache -Force -ErrorAction Stop
[Console]::Write('OK')
"#;
fn maintenance_script(args: &[&str]) -> io::Result<&'static str> {
    match args {
        [] => Ok(RESTORE_POINT),
        ["Optimize-Volume • Analyze"] => Ok(ANALYZE),
        ["Optimize-Volume • ReTrim"] => Ok(RETRIM),
        ["Delete-DeliveryOptimizationCache"] => Ok(DELIVERY),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}
fn report(r: &Report) -> io::Result<String> {
    if r.1 == POWERSHELL {
        if unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } == 0 {
            return Err(io::Error::other(localized!(
                "Abra o TR Tweaks como administrador.",
                "Run TR Tweaks as administrator.",
                "Abre TR Tweaks como administrador."
            )));
        }
        return crate::shell::run(maintenance_script(r.2)?);
    }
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
    Ok(msg)
}
#[derive(Default)]
pub struct Diagnostics {
    job: Option<JoinHandle<io::Result<String>>>,
    text: String,
    filter: String,
    title: String,
    pending: Option<usize>,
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
    fn result(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        ui.colored_label(colors.accent, &self.title);
        if self.job.is_some() {
            crate::ui::motion::loading(ui);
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
}
#[test]
fn query_power() {
    assert!(!report(&REPORTS[0]).unwrap().is_empty());
}
pub(crate) mod energy;
pub(crate) fn maintenance_task(i: usize) -> io::Result<String> {
    let r = MAINTENANCE.get(i).ok_or(io::ErrorKind::InvalidInput)?;
    crate::admin::confirm(tr(r.0))?;
    report(r)
}
pub use energy::Energy;
const MAINTENANCE: &[Report] = &[
    Report(
        [
            "Criar ponto de restauração",
            "Create restore point",
            "Crear punto de restauración",
        ],
        POWERSHELL,
        &[],
    ),
    Report(
        ["Limpar cache DNS", "Flush DNS cache", "Vaciar caché DNS"],
        "ipconfig.exe",
        &["/flushdns"],
    ),
    Report(
        [
            "Analisar espaço dos componentes do Windows",
            "Analyze Windows component store",
            "Analizar espacio de componentes de Windows",
        ],
        "Dism.exe",
        &["/Online", "/Cleanup-Image", "/AnalyzeComponentStore"],
    ),
    Report(
        [
            "Limpar componentes substituídos (sem desfazer)",
            "Clean superseded components (no undo)",
            "Limpiar componentes reemplazados (sin deshacer)",
        ],
        "Dism.exe",
        &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
    ),
    Report(
        [
            "Consultar integridade da imagem",
            "Check image health",
            "Consultar estado de la imagen",
        ],
        "Dism.exe",
        &["/Online", "/Cleanup-Image", "/CheckHealth"],
    ),
    Report(
        [
            "Verificar arquivos sem reparar",
            "Verify files without repairing",
            "Verificar archivos sin reparar",
        ],
        "sfc.exe",
        &["/verifyonly"],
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
    Report(
        [
            "Analisar volume do Windows",
            "Analyze Windows volume",
            "Analizar volumen de Windows",
        ],
        POWERSHELL,
        &["Optimize-Volume • Analyze"],
    ),
    Report(
        [
            "ReTrim no SSD do Windows",
            "ReTrim the Windows SSD",
            "ReTrim en el SSD de Windows",
        ],
        POWERSHELL,
        &["Optimize-Volume • ReTrim"],
    ),
    Report(
        [
            "Limpar cache de Otimização de Entrega (irreversível)",
            "Clear Delivery Optimization cache (permanent)",
            "Borrar caché de Optimización de distribución (permanente)",
        ],
        POWERSHELL,
        &["Delete-DeliveryOptimizationCache"],
    ),
];
impl Diagnostics {
    pub fn maintenance(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        self.poll(ui);
        crate::ui::motion::banner(
            ui,
            "\u{e90f}",
            &localized!(
                "Manutenção do Windows",
                "Windows maintenance",
                "Mantenimiento de Windows"
            ),
            &localized!(
                "Execute reparos apenas em caso de falhas. SFC e DISM exigem administrador, podem alterar arquivos protegidos e levar vários minutos. DISM pode baixar arquivos. Sem reversão pelo TR Tweaks. Aguarde a conclusão.",
                "Use repairs for faults only. SFC and DISM require admin, may change protected files and take several minutes. DISM may download files. No undo in TR Tweaks. Wait for completion.",
                "Repara solo ante fallos. SFC y DISM requieren administrador, pueden cambiar archivos protegidos y tardar varios minutos. DISM puede descargar archivos. Sin reversión en TR Tweaks. Espera al final."
            ),
            colors.accent,
        );
        for (i, r) in MAINTENANCE.iter().enumerate() {
            match i {
                0 => crate::performance::section(
                    ui,
                    &localized!(
                        "Proteção do sistema",
                        "System protection",
                        "Protección del sistema"
                    ),
                ),
                1 => crate::performance::section(ui, "DNS"),
                2 => crate::performance::section(
                    ui,
                    &localized!("Armazenamento", "Storage", "Almacenamiento"),
                ),
                4 => crate::performance::section(
                    ui,
                    &localized!(
                        "Verificação sem reparos",
                        "Checks without repairs",
                        "Verificación sin reparaciones"
                    ),
                ),
                8 => crate::performance::section(ui, "PowerShell"),
                6 => crate::performance::section(
                    ui,
                    &localized!("Reparos", "Repairs", "Reparaciones"),
                ),
                _ => {}
            }
            let (glyph, accent) = match i {
                0 => ("\u{ea18}", colors.mint),
                1 => ("\u{e701}", colors.accent),
                2 | 3 => ("\u{eda2}", colors.violet),
                4 | 5 => ("\u{e9d9}", colors.mint),
                6 | 7 => ("\u{e90f}", colors.amber),
                _ => ("\u{e756}", colors.accent),
            };
            if ui
                .add_enabled_ui(self.job.is_none(), |ui| {
                    crate::ui::panel::action_row(ui, glyph, tr(r.0), accent).clicked()
                })
                .inner
            {
                self.pending = Some(i)
            }
        }
        if let Some(index) = self.pending {
            let modal = egui::Modal::new(egui::Id::unique("maintenance-review"))
                .show(ui.ctx(), |ui| self.review_task(ui, index));
            if modal.should_close() {
                self.pending = None;
            }
        }
        self.result(ui)
    }
    fn review_task(&mut self, ui: &mut egui::Ui, index: usize) {
        let r = &MAINTENANCE[index];
        ui.set_width(450.);
        ui.label(egui::RichText::new(tr(r.0)).font(crate::ui::bold(19.)));
        if (2..8).contains(&index) {
            ui.weak(localized!(
                    "SFC e DISM exigem administrador e podem levar vários minutos. Os reparos podem alterar arquivos protegidos e não podem ser desfeitos no TR Tweaks.",
                    "SFC and DISM require administrator rights and may take several minutes. Repairs can change protected files and cannot be undone in TR Tweaks.",
                    "SFC y DISM requieren administrador y pueden tardar varios minutos. Las reparaciones pueden cambiar archivos protegidos y no se pueden deshacer en TR Tweaks."
                ));
        }
        if r.1 == POWERSHELL && !r.2.is_empty() {
            ui.monospace(r.2[0]);
            ui.weak(match index {
                8 => localized!(
                    "Somente análise, sem otimizar.",
                    "Analysis only.",
                    "Solo análisis."
                ),
                9 => localized!(
                    "Reenvia informações de espaço livre ao SSD. Não desfragmenta.",
                    "Resends free-space information to the SSD. No defragmentation.",
                    "Reenvía información de espacio libre al SSD. Sin desfragmentar."
                ),
                _ => localized!(
                    "Preserva arquivos fixados. Pode exigir novos downloads.",
                    "Keeps pinned files. May require downloading again.",
                    "Conserva archivos fijados. Puede requerir nuevas descargas."
                ),
            });
        } else if r.1 == POWERSHELL {
            ui.monospace("Checkpoint-Computer · MODIFY_SETTINGS");
            ui.weak(localized!("Requer administrador e Proteção do Sistema ativa. O Windows pode limitar a criação a um ponto por dia.","Requires administrator and System Protection. Windows may allow only one checkpoint per day.","Requiere administrador y Protección del sistema. Windows puede limitar la creación a un punto por día."));
        } else {
            ui.monospace(format!("{} {}", r.1, r.2.join(" ")));
        }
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
            self.job = Some(std::thread::spawn(move || {
                if crate::admin::elevated() {
                    report(r)
                } else {
                    crate::admin::request(crate::admin::Task::Maintenance(index))
                }
            }));
        }
        if ui.button(crate::l10n::t("Cancelar")).clicked() {
            self.pending = None;
        }
    }
}
#[test]
fn verify_restore_point_with_simulated_windows() {
    let script = RESTORE_POINT
        .replace("Checkpoint-Computer", "New-MockPoint")
        .replace("Get-ComputerRestorePoint", "Get-MockPoints");
    let mock = r#"function New-MockPoint($Description,$RestorePointType,$WarningAction){$script:created=$Description}
function Get-MockPoints { [pscustomobject]@{Description=$script:created;SequenceNumber=42} }
"#;
    let result = crate::shell::run(&format!("{mock}{script}")).unwrap();
    assert!(result.starts_with("TR Tweaks ") && result.ends_with(" #42"));
    let stale = mock.replace("Description=$script:created", "Description='old'");
    assert!(crate::shell::run(&format!("{stale}{script}")).is_err());
}
#[test]
fn fixed_commands_use_system_files() {
    for r in REPORTS.iter().chain(MAINTENANCE) {
        assert!(system_file(r.1).unwrap().is_file(), "{}", r.1);
    }
}

#[test]
fn maintenance_allowlist_and_ssd_guard() {
    assert!(maintenance_script(&["unknown"]).is_err());
    for r in MAINTENANCE.iter().filter(|r| r.1 == POWERSHELL) {
        let script = maintenance_script(r.2).unwrap();
        crate::shell::with_input("[void][scriptblock]::Create($env:TRTWEAKS_INPUT)", script)
            .unwrap();
    }
    let mock = r#"
function Get-Volume { [pscustomobject]@{DriveType='Fixed';FileSystem='NTFS';HealthStatus='Healthy'} }
function Get-Partition { 'part' }
function Get-Disk { process { [pscustomobject]@{UniqueId='x';IsReadOnly=$false} } }
function Get-PhysicalDisk { [pscustomobject]@{UniqueId='x';MediaType=$env:TRTWEAKS_INPUT;HealthStatus='Healthy'} }
function Optimize-Volume { param([switch]$ReTrim) if (!$ReTrim) { throw 'unexpected' }; 'mock retrim' }
"#;
    let script = format!("{mock}\n{RETRIM}");
    assert!(crate::shell::with_input(&script, "HDD").is_err());
    assert!(
        crate::shell::with_input(&script, "SSD")
            .unwrap()
            .contains("mock retrim")
    );
}

#[test]
fn delivery_cache_skips_busy_or_pinned() {
    let mock = r#"
function Get-DeliveryOptimizationStatus { [pscustomobject]@{Status=$env:TRTWEAKS_INPUT} }
function Delete-DeliveryOptimizationCache { param([switch]$IncludePinnedFiles,[switch]$Force) if ($IncludePinnedFiles -or !$Force) {throw 'pinned'}; 'mock cleared' }
"#;
    let script = format!("{mock}\n{DELIVERY}");
    assert!(crate::shell::with_input(&script, "Downloading").is_err());
    assert!(
        crate::shell::with_input(&script, "Complete")
            .unwrap()
            .contains("mock cleared")
    );
}

#[test]
fn maintenance_review_is_cancelable_before_any_execution() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut panel = Diagnostics::default();
    for index in 0..MAINTENANCE.len() {
        panel.pending = Some(index);
        for close in [false, false, true] {
            let mut input = egui::RawInput::default();
            if close {
                input.events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            crate::ui::test_frame(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| panel.maintenance(ui));
            });
            assert!(panel.job.is_none());
            assert_eq!(panel.pending, (!close).then_some(index));
        }
    }
}
