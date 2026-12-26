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
fn boost(state: &Plans) -> Option<&str> {
    let mut matches = state
        .choices
        .iter()
        .filter(|(_, name)| name.eq_ignore_ascii_case("(Dynamic Boost Performance)"));
    let id = &matches.next()?.0;
    matches.next().is_none().then_some(id)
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
    if (view.undo.is_none() && boost(view) != Some(dest))
        || !guid(dest)
        || !view.choices.iter().any(|(id, _)| id == dest)
        || &plans()? != view
    {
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
        crate::ui::motion::banner(
            ui,
            "\u{e945}",
            "Dynamic Boost Performance",
            &localized!(
                "Pode aumentar o consumo, a temperatura e o ruído.",
                "May increase power use, heat and noise.",
                "Puede aumentar el consumo, la temperatura y el ruido."
            ),
            crate::ui::IRIS,
        );
        let mut refresh = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(localized!(
                    "Planos de energia",
                    "Power plans",
                    "Planes de energía"
                ))
                .font(crate::ui::bold(17.)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                refresh = ui
                    .button(localized!("Atualizar", "Refresh", "Actualizar"))
                    .clicked();
            });
        });
        if refresh || (self.state.is_none() && self.msg.is_empty()) {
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
            let name = |id: &str| {
                state
                    .choices
                    .iter()
                    .find(|(key, _)| key == id)
                    .map(|(_, s)| s.trim_matches(['(', ')']))
                    .unwrap_or("?")
            };
            let target = state
                .undo
                .as_ref()
                .map(|b| b.old.as_str())
                .or_else(|| boost(state));
            crate::ui::frame(crate::ui::CARD, 18)
                .corner_radius(20.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let entry =
                        |ui: &mut egui::Ui, label: String, id: &str, color: egui::Color32| {
                            ui.colored_label(color, label);
                            ui.label(egui::RichText::new(name(id)).font(crate::ui::bold(20.)))
                                .on_hover_text(id);
                        };
                    entry(
                        ui,
                        localized!("Em uso", "In use", "En uso"),
                        &state.current,
                        CYAN,
                    );
                    if let Some(dest) = target.filter(|id| *id != state.current) {
                        ui.add_space(3.);
                        ui.separator();
                        ui.add_space(3.);
                        let label = if state.undo.is_some() {
                            localized!("Plano anterior", "Previous plan", "Plan anterior")
                        } else {
                            localized!("Disponível", "Available", "Disponible")
                        };
                        entry(ui, label, dest, crate::ui::IRIS);
                    }
                });
            ui.add_space(4.);
            if let Some(id) = target {
                let restore = state.undo.is_some();
                if self.pending.is_none()
                    && (restore || id != state.current)
                    && ui
                        .add(button(
                            &if restore {
                                localized!(
                                    "Restaurar anterior",
                                    "Restore previous",
                                    "Restaurar anterior"
                                )
                            } else {
                                localized!(
                                    "Ativar Dynamic Boost",
                                    "Activate Dynamic Boost",
                                    "Activar Dynamic Boost"
                                )
                            },
                            true,
                        ))
                        .clicked()
                {
                    self.pending = Some(id.to_owned())
                }
            } else {
                ui.label(localized!(
                    "Instale um único plano Dynamic Boost Performance no Windows.",
                    "Install a single Dynamic Boost Performance plan in Windows.",
                    "Instala un único plan Dynamic Boost Performance en Windows."
                ));
            }
            if let Some(id) = &self.pending {
                ui.label(format!("{} → {}", name(&state.current), name(id)));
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
    assert_eq!(boost(&state), None);
    let mut state = parse_plans(&list.replace("custom", "Dynamic Boost Performance"), id).unwrap();
    assert_eq!(boost(&state), Some(id));
    state.choices.push(state.choices[0].clone());
    assert_eq!(boost(&state), None);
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
