//! Local, explicitly confirmed changes only. Never called from a preset.
//! Track the absence of each value so that restore removes only our changes.
use super::{Policy, Status};
use crate::{
    egui, localized,
    ui::{bold, button, frame, motion},
};
use std::{io, thread::JoinHandle, time::Duration};
use windows_sys::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE};

const MEMORY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
const VBS: Policy = Policy {
    path: r"SOFTWARE\Policies\Microsoft\Windows\DeviceGuard",
    name: "EnableVirtualizationBasedSecurity",
    value: 0,
    title: [
        "Segurança baseada em virtualização (VBS)",
        "Virtualization-based security (VBS)",
        "Seguridad basada en virtualización (VBS)",
    ],
    note: [
        "Desligar o VBS pode reduzir a proteção de credenciais e a integridade da memória. Políticas e bloqueios de firmware podem manter o VBS ativo.",
        "Turning off VBS can reduce credential and memory integrity protections. Policies and firmware locks may keep VBS running.",
        "Desactivar VBS puede reducir la protección de credenciales e integridad de memoria. Las directivas y el firmware pueden mantener VBS activo.",
    ],
};
// KB4073119 documents this pair for Spectre v2 and Meltdown. This is not
// a universal switch for every CPU mitigation.
const CPU: Policy = Policy {
    path: MEMORY,
    name: "FeatureSettingsOverride",
    value: 3,
    title: [
        "Mitigações de CPU · Spectre v2 e Meltdown",
        "CPU mitigations · Spectre v2 and Meltdown",
        "Mitigaciones de CPU · Spectre v2 y Meltdown",
    ],
    note: [
        "Reduz a proteção contra leitura indevida de dados entre processos. Outras mitigações podem ser afetadas conforme o processador e o Windows.",
        "Reduces protection against cross-process data leaks. Other mitigations may be affected depending on the processor and Windows.",
        "Reduce la protección contra fugas de datos entre procesos. Puede afectar otras mitigaciones según el procesador y Windows.",
    ],
};
const MASK: Policy = Policy {
    name: "FeatureSettingsOverrideMask",
    ..CPU
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Feature {
    Vbs,
    Cpu,
}
impl Feature {
    fn entries(self) -> &'static [Policy] {
        match self {
            Self::Vbs => &[VBS],
            Self::Cpu => &[CPU, MASK],
        }
    }
    fn status(self, root: HKEY) -> io::Result<Status> {
        let mut applied = 0;
        let mut missing = false;
        for p in self.entries() {
            match p.status(root)? {
                Status::External => return Ok(Status::External),
                Status::Available => {}
                Status::Missing => missing = true,
                Status::Applied => applied += 1,
            }
        }
        Ok(
            if missing || (applied > 0 && applied < self.entries().len()) {
                Status::Missing
            } else if applied > 0 {
                Status::Applied
            } else {
                Status::Available
            },
        )
    }

    fn available(self, status: Status, running: Option<u8>) -> bool {
        match status {
            Status::Available if self == Self::Vbs => matches!(running, Some(1 | 2)),
            Status::External => false,
            _ => true,
        }
    }
    fn change(self, root: HKEY, preview: Status) -> io::Result<()> {
        if preview == Status::External || self.status(root)? != preview {
            return Err(io::Error::other("Revisão desatualizada"));
        }
        let entries = self.entries();
        if preview == Status::Available {
            for (i, p) in entries.iter().enumerate() {
                if let Err(e) = p.commit(root, Status::Available) {
                    for done in entries[..i].iter().rev() {
                        done.commit(root, Status::Applied)?;
                    }
                    return Err(e);
                }
            }
        } else {
            for p in entries.iter().rev() {
                let status = p.status(root)?;
                if status != Status::Available {
                    p.commit(root, status)?;
                }
            }
        }
        let expected = if preview == Status::Available {
            Status::Applied
        } else {
            Status::Available
        };
        if self.status(root)? != expected {
            return Err(io::Error::other("Falha na verificação"));
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Panel {
    states: Vec<(Feature, io::Result<Status>)>,
    pending: Option<(Feature, Status)>,
    acknowledged: bool,
    job: Option<JoinHandle<Option<u8>>>,
    running: Option<u8>,
    note: String,
}

impl Panel {
    pub fn refresh(&mut self) {
        self.pending = None;
        self.acknowledged = false;
        self.states = [Feature::Vbs, Feature::Cpu]
            .into_iter()
            .map(|f| (f, f.status(HKEY_LOCAL_MACHINE)))
            .collect();
        self.running = None;
        self.note.clear();
        if self.job.is_none() {
            self.job = Some(std::thread::spawn(|| {
                crate::shell::run(r"(Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard).VirtualizationBasedSecurityStatus")
                    .ok()?.trim().parse().ok()
            }));
        }
    }

    pub fn warning(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            self.running = self.job.take().unwrap().join().ok().flatten();
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(180));
        }
        if self.running == Some(0)
            || self
                .states
                .iter()
                .any(|(_, r)| matches!(r, Ok(Status::Applied | Status::Missing)))
        {
            ui.colored_label(colors.danger, localized!("Proteção reduzida ou alteração pendente. Confira VBS e CPU em Segurança avançada.","Reduced protection or pending change. Review VBS and CPU in Advanced security.","Protección reducida o cambio pendiente. Revisa VBS y CPU en Seguridad avanzada."));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        crate::performance::section(
            ui,
            &localized!(
                "Proteções do Windows",
                "Windows protections",
                "Protecciones de Windows"
            ),
        );
        ui.weak(localized!(
            "Desativar proteções reduz a segurança. O impacto no desempenho varia conforme o processador e a tarefa. Reinicie após a alteração.",
            "Disabling protections reduces security. Performance impact depends on the processor and workload. Restart after changes.",
            "Desactivar protecciones reduce la seguridad. El impacto en el rendimiento depende del procesador y de la tarea. Reinicia tras el cambio."
        ));
        if !self.note.is_empty() {
            ui.colored_label(colors.accent, &self.note);
        }
        for (feature, row) in &self.states {
            let p = &feature.entries()[0];
            frame(colors.card, 14).corner_radius(16.).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(super::tr(p.title)).font(bold(16.)));
                ui.weak(super::tr(p.note));
                if *feature == Feature::Vbs {
                    let status = match (self.job.is_some(), self.running) {
                        (true, _) => {
                            localized!("Consultando VBS…", "Checking VBS…", "Consultando VBS…")
                        }
                        (_, Some(2)) => {
                            localized!("VBS em execução", "VBS running", "VBS en ejecución")
                        }
                        (_, Some(1)) => localized!(
                            "VBS configurado, sem execução",
                            "VBS enabled but not running",
                            "VBS configurado sin ejecución"
                        ),
                        (_, Some(0)) => localized!("VBS inativo", "VBS inactive", "VBS inactivo"),
                        _ => localized!(
                            "Estado do VBS indisponível",
                            "VBS status unavailable",
                            "Estado de VBS no disponible"
                        ),
                    };
                    ui.colored_label(colors.accent, status);
                }
                ui.horizontal_wrapped(|ui| {
                    let status = match row {
                        Ok(Status::External) => {
                            ui.weak(localized!(
                                "Configuração externa preservada",
                                "External configuration protected",
                                "Configuración externa protegida"
                            ));
                            return;
                        }
                        Err(e) => {
                            ui.colored_label(colors.danger, e.to_string());
                            return;
                        }
                        Ok(s) => *s,
                    };
                    if !feature.available(status, self.running) {
                        return;
                    }
                    let text = match status {
                        Status::Applied => localized!(
                            "Desativação configurada",
                            "Disable setting saved",
                            "Desactivación configurada"
                        ),
                        Status::Available => localized!(
                            "Padrão do Windows",
                            "Windows default",
                            "Predeterminado de Windows"
                        ),
                        _ => localized!(
                            "Configuração parcial",
                            "Partial configuration",
                            "Configuración parcial"
                        ),
                    };
                    ui.label(text);
                    let disable = status == Status::Available;
                    let label = if disable {
                        localized!("Desativar…", "Disable…", "Desactivar…")
                    } else {
                        localized!("Restaurar…", "Restore…", "Restaurar…")
                    };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(label).color(if disable {
                                colors.danger
                            } else {
                                colors.accent
                            }))
                            .fill(colors.field),
                        )
                        .clicked()
                    {
                        self.pending = Some((*feature, status));
                        self.acknowledged = false;
                    }
                });
            });
        }
    }
    fn ready(&self) -> bool {
        self.pending.is_some_and(|(feature, status)| {
            feature.available(status, self.running)
                && (status != Status::Available || self.acknowledged)
        })
    }
    pub fn confirm(&mut self, ui: &egui::Ui) {
        let colors = crate::ui::palette(ui);
        let Some((feature, status)) = self.pending else {
            return;
        };
        let disable = status == Status::Available;
        let mut cancel = false;
        let mut accept = false;
        let p = &feature.entries()[0];
        let reduced = !motion::enabled(ui);
        let modal = egui::Modal::new(egui::Id::unique("protection-confirm")).show(ui.ctx(), |ui| {
            if reduced {ui.style_mut().animation_time=0.;}
            ui.set_width(470.);
            ui.label(egui::RichText::new(super::tr(p.title)).font(bold(18.)));
            if disable{
                ui.colored_label(colors.danger,super::tr(p.note));
                ui.label(localized!(
                    "Afeta todas as contas. Mantenha a proteção em computadores compartilhados ou de trabalho.",
                    "Affects all accounts. Keep protections on for work or shared PCs.",
                    "Afecta a todas las cuentas. Mantén la protección en equipos compartidos o de trabajo."
                ));
                motion::toggle(ui,&mut self.acknowledged,&localized!("Entendo que isso reduz a segurança do PC.","I understand this reduces PC security.","Entiendo que esto reduce la seguridad del equipo."));
            }else{
                ui.label(localized!("Remover apenas as alterações do TR Tweaks e voltar ao padrão do Windows.","Remove only TR Tweaks changes and restore Windows defaults.","Quitar solo los cambios de TR Tweaks y restaurar los valores predeterminados."));
            }
            ui.weak(localized!("Reinicie manualmente para concluir.","Restart manually to finish.","Reinicia manualmente para finalizar."));
            ui.horizontal(|ui|{
                cancel=ui.button(crate::l10n::t("Cancelar")).clicked();
                let label=if disable {localized!("Desativar","Disable","Desactivar")}else{localized!("Restaurar","Restore","Restaurar")};
                accept=ui.add_enabled(self.ready(),button(&label,true)).clicked();
            });
        });
        if cancel || modal.should_close() {
            self.pending = None;
        } else if accept && self.ready() {
            let result = if crate::admin::elevated() {
                feature.change(HKEY_LOCAL_MACHINE, status)
            } else {
                crate::admin::request(crate::admin::Task::Protection(
                    feature == Feature::Vbs,
                    status as u8,
                ))
                .map(|_| ())
            };
            self.refresh();
            self.note = match result {
                Ok(()) => localized!(
                    "Configuração verificada. Reinicie o PC para concluir.",
                    "Setting verified. Restart your PC to finish.",
                    "Configuración verificada. Reinicia para finalizar."
                ),
                Err(e) => e.to_string(),
            };
        }
    }
}

pub(crate) fn run_protection(vbs: bool, s: u8) -> io::Result<()> {
    let feature = if vbs { Feature::Vbs } else { Feature::Cpu };
    let status = feature.status(HKEY_LOCAL_MACHINE)?;
    if status as u8 != s || status == Status::External {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if vbs && status == Status::Available {
        let current = crate::shell::run(
            r"(Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard).VirtualizationBasedSecurityStatus",
        )?;
        if !feature.available(status, current.trim().parse().ok()) {
            return Err(io::Error::other("Confira o estado do VBS."));
        }
    }
    let policy = &feature.entries()[0];
    let operation = if status == Status::Available {
        "DESATIVAR • Reduz a segurança de todas as contas"
    } else {
        "Restaurar"
    };
    crate::admin::confirm(&format!(
        "{operation}\n{}\n{}",
        super::tr(policy.title),
        super::tr(policy.note)
    ))?;
    feature.change(HKEY_LOCAL_MACHINE, status)
}

#[cfg(test)]
pub(super) fn check_disposable_key(root: HKEY) {
    use super::{read, write};
    for f in [Feature::Vbs, Feature::Cpu] {
        assert_eq!(f.status(root).unwrap(), Status::Available);
        f.change(root, Status::Available).unwrap();
        assert_eq!(f.status(root).unwrap(), Status::Applied);
        assert!(f.change(root, Status::Available).is_err());
        for p in f.entries() {
            assert_eq!(read(root, p.path, p.name).unwrap(), Some(p.value));
        }
        f.change(root, Status::Applied).unwrap();
        assert_eq!(f.status(root).unwrap(), Status::Available);
    }
    CPU.commit(root, Status::Available).unwrap();
    assert_eq!(Feature::Cpu.status(root).unwrap(), Status::Missing);
    Feature::Cpu.change(root, Status::Missing).unwrap();
    write(root, MEMORY, MASK.name, None, Some(42)).unwrap();
    assert_eq!(Feature::Cpu.status(root).unwrap(), Status::External);
    assert!(Feature::Cpu.change(root, Status::Available).is_err());
    assert_eq!(read(root, MEMORY, CPU.name).unwrap(), None);
    assert_eq!(read(root, MEMORY, MASK.name).unwrap(), Some(42));
}

#[test]
fn require_consent_and_valid_status() {
    let mut panel = Panel::default();
    for f in [Feature::Cpu, Feature::Vbs] {
        panel.pending = Some((f, Status::Available));
        panel.acknowledged = false;
        panel.running = Some(2);
        assert!(!panel.ready());
        panel.acknowledged = true;
        assert!(panel.ready());
        panel.pending = Some((f, Status::External));
        assert!(!panel.ready());
    }
    panel.pending = Some((Feature::Vbs, Status::Available));
    for state in [None, Some(0), Some(9)] {
        panel.running = state;
        assert!(!panel.ready());
    }
    panel.pending = Some((Feature::Vbs, Status::Applied));
    panel.acknowledged = false;
    assert!(panel.ready());
}
