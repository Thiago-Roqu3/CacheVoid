use crate::{
    egui, localized,
    performance::system_file,
    ui::{CYAN, button},
};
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
}
#[test]
fn query_power() {
    assert!(!report(&REPORTS[0]).unwrap().is_empty());
}
mod energy;
pub use energy::Energy;
const MAINTENANCE: &[Report] = &[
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
        crate::ui::motion::banner(
            ui,
            "\u{e90f}",
            &localized!(
                "Manutenção do Windows",
                "Windows maintenance",
                "Mantenimiento de Windows"
            ),
            &localized!(
                "Execute reparos apenas em caso de falhas. SFC e DISM exigem administrador, podem alterar arquivos protegidos e levar vários minutos. DISM pode baixar arquivos. Sem reversão pelo CacheVoid. Aguarde a conclusão.",
                "Use repairs for faults only. SFC and DISM require admin, may change protected files and take several minutes. DISM may download files. No undo in CacheVoid. Wait for completion.",
                "Repara solo ante fallos. SFC y DISM requieren administrador, pueden cambiar archivos protegidos y tardar varios minutos. DISM puede descargar archivos. Sin reversión en CacheVoid. Espera al final."
            ),
            CYAN,
        );
        for (i, r) in MAINTENANCE.iter().enumerate() {
            match i {
                0 => crate::performance::section(ui, "DNS"),
                1 => crate::performance::section(
                    ui,
                    &localized!("Armazenamento", "Storage", "Almacenamiento"),
                ),
                3 => crate::performance::section(
                    ui,
                    &localized!("Reparos", "Repairs", "Reparaciones"),
                ),
                _ => {}
            }
            if ui
                .add_enabled(
                    self.job.is_none(),
                    button(tr(r.0), self.pending == Some(i))
                        .min_size(egui::vec2(ui.available_width(), 44.)),
                )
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
