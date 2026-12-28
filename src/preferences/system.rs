//! Machine policies are opt-in, never part of a preset. Only values that were
//! absent can be created. Record ownership in HKLM, outside the user profile.
use super::{check, wide};
pub(crate) mod protections;
use crate::{
    egui, localized,
    ui::{bold, button, frame},
};
use std::{io, ptr::null_mut};
use windows_sys::Win32::{System::Registry::*, UI::Shell::IsUserAnAdmin};

type Labels = [&'static str; 3];
fn tr(text: Labels) -> &'static str {
    text[usize::from(crate::l10n::language().min(2))]
}
const OWNED: &str = r"SOFTWARE\TR Tweaks\Policies";
const PREVIOUS_OWNER: &str = r"SOFTWARE\CacheVoid\Policies";
const SYSTEM: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";

struct Policy {
    path: &'static str,
    name: &'static str,
    value: u32,
    title: Labels,
    note: Labels,
}
const POLICIES: &[Policy] = &[
    Policy {
        path: r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
        name: "DODownloadMode",
        value: 0,
        title: [
            "Evitar troca de atualizações entre PCs",
            "Stop peer-to-peer update transfers",
            "Evitar el intercambio de actualizaciones entre equipos",
        ],
        note: [
            "Mantém os downloads pelo Windows Update. Pode aumentar o uso da internet em redes com vários PCs.",
            "Keeps Windows Update downloads. Internet use may rise on networks with multiple PCs.",
            "Mantiene Windows Update. Puede elevar el tráfico de internet en redes con varios equipos.",
        ],
    },
    Policy {
        path: r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy",
        name: "LetAppsRunInBackground",
        value: 2,
        title: [
            "Limitar apps da Store em segundo plano",
            "Restrict background Store apps",
            "Limitar aplicaciones de la Store en segundo plano",
        ],
        note: [
            "Pode impedir notificações e sincronização de mensagens e e-mails. Não controla todos os programas de desktop.",
            "May stop notifications and message or email sync. Does not cover all desktop apps.",
            "Puede impedir avisos y la sincronización de mensajes y correos. No controla todos los programas de escritorio.",
        ],
    },
    Policy {
        path: SYSTEM,
        name: "EnableCdp",
        value: 0,
        title: [
            "Desligar experiências entre dispositivos",
            "Disable cross-device experiences",
            "Desactivar experiencias entre dispositivos",
        ],
        note: [
            "Interrompe a descoberta e a continuidade de atividades entre dispositivos da conta.",
            "Stops discovery and activity handoff between account devices.",
            "Interrumpe la detección y continuidad de actividades entre dispositivos de la cuenta.",
        ],
    },
    Policy {
        path: SYSTEM,
        name: "AllowCrossDeviceClipboard",
        value: 0,
        title: [
            "Desativar sincronização da área de transferência",
            "Disable clipboard sync",
            "Desactivar la sincronización del portapapeles",
        ],
        note: [
            "O conteúdo copiado fica disponível localmente.",
            "Copied content remains available locally.",
            "El contenido copiado sigue disponible localmente.",
        ],
    },
    Policy {
        path: SYSTEM,
        name: "PublishUserActivities",
        value: 0,
        title: [
            "Limitar publicação de atividades",
            "Restrict activity publishing",
            "Limitar la publicación de actividades",
        ],
        note: [
            "Impede que aplicativos publiquem atividades no histórico do Windows quando compatível.",
            "Stops apps from publishing to Windows activity history where supported.",
            "Impide la publicación de actividades en el historial de Windows si es compatible.",
        ],
    },
    Policy {
        path: SYSTEM,
        name: "UploadUserActivities",
        value: 0,
        title: [
            "Impedir envio do histórico de atividades",
            "Stop activity history uploads",
            "Impedir el envío del historial de actividad",
        ],
        note: [
            "Limita a sincronização de atividades em versões do Windows que ainda oferecem o recurso.",
            "Limits activity syncing on versions of Windows that still support it.",
            "Limita la sincronización de actividades en versiones de Windows que aún la admiten.",
        ],
    },
    Policy {
        path: r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
        name: "AllowGameDVR",
        value: 0,
        title: [
            "Desativar gravação de jogos do Windows",
            "Disable Windows game recording",
            "Desactivar grabación de juegos de Windows",
        ],
        note: [
            "Bloqueia gravação e transmissão da Game Bar para todas as contas nas edições compatíveis.",
            "Blocks Game Bar recording and broadcasting for all accounts on supported editions.",
            "Bloquea grabaciones y transmisiones de Game Bar en ediciones compatibles.",
        ],
    },
    Policy {
        path: r"SOFTWARE\Policies\Microsoft\Dsh",
        name: "AllowNewsAndInterests",
        value: 0,
        title: [
            "Desativar Widgets do Windows 11",
            "Disable Windows 11 Widgets",
            "Desactivar Widgets de Windows 11",
        ],
        note: [
            "Oculta o painel e os atalhos de Widgets. Pode exigir novo login.",
            "Hides the Widgets board and shortcuts. Sign in again if necessary.",
            "Oculta el panel de Widgets y sus accesos. Puede requerir iniciar sesión de nuevo.",
        ],
    },
    Policy {
        path: r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
        name: "AllowCloudSearch",
        value: 0,
        title: [
            "Restringir pesquisa na nuvem",
            "Restrict cloud search",
            "Limitar búsqueda en la nube",
        ],
        note: [
            "Exclui conteúdo de contas na nuvem dos resultados do Windows Search. Mantém o índice local.",
            "Excludes cloud account results from Windows Search. Keeps local indexing.",
            "Excluye resultados de cuentas en la nube y conserva el índice local.",
        ],
    },
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Available,
    Applied,
    External,
    Missing,
}

pub(crate) fn read(root: HKEY, path: &str, name: &str) -> io::Result<Option<u32>> {
    let mut value = 0u32;
    let mut size = 4;
    let code = unsafe {
        RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    if code == 2 {
        return Ok(None);
    }
    check(code)?;
    if size != 4 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(value))
}

pub(crate) fn write(
    root: HKEY,
    path: &str,
    name: &str,
    expected: Option<u32>,
    desired: Option<u32>,
) -> io::Result<()> {
    if read(root, path, name)? != expected {
        return Err(io::Error::other("Revisão desatualizada"));
    }
    let key = wide(path);
    let field = wide(name);
    check(unsafe {
        match desired {
            Some(v) => RegSetKeyValueW(
                root,
                key.as_ptr(),
                field.as_ptr(),
                REG_DWORD,
                (&v as *const u32).cast(),
                4,
            ),
            None => RegDeleteKeyValueW(root, key.as_ptr(), field.as_ptr()),
        }
    })?;
    if read(root, path, name)? != desired {
        return Err(io::Error::other("Falha na verificação"));
    }
    Ok(())
}

impl Policy {
    fn status(&self, root: HKEY) -> io::Result<Status> {
        let value = read(root, self.path, self.name)?;
        let marker = match (
            read(root, OWNED, self.name)?,
            read(root, PREVIOUS_OWNER, self.name)?,
        ) {
            (Some(_), Some(_)) => return Ok(Status::External),
            (active, previous) => active.or(previous),
        };
        Ok(match (value, marker) {
            (None, None) => Status::Available,
            (Some(n), Some(m)) if n == self.value && m == n => Status::Applied,
            (None, Some(m)) if m == self.value => Status::Missing,
            _ => Status::External,
        })
    }
    fn commit(&self, root: HKEY, preview: Status) -> io::Result<()> {
        if self.status(root)? != preview {
            return Err(io::Error::other("Revisão desatualizada"));
        }
        let on = Some(self.value);
        match preview {
            Status::Available => {
                write(root, self.path, self.name, None, on)?;
                if let Err(e) = write(root, OWNED, self.name, None, on) {
                    write(root, self.path, self.name, on, None)?;
                    return Err(e);
                }
            }
            Status::Applied | Status::Missing => {
                if preview == Status::Applied {
                    write(root, self.path, self.name, on, None)?;
                }
                let owner = if read(root, OWNED, self.name)?.is_some() {
                    OWNED
                } else {
                    PREVIOUS_OWNER
                };
                write(root, owner, self.name, on, None)?;
            }
            Status::External => return Err(io::ErrorKind::PermissionDenied.into()),
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Panel {
    protections: protections::Panel,
    rows: Vec<io::Result<Status>>,
    pending: Option<(usize, Status)>,
    note: String,
    admin: bool,
}
impl Panel {
    fn refresh(&mut self) {
        self.admin = unsafe { IsUserAnAdmin() != 0 };
        self.protections.refresh();
        self.pending = None;
        self.rows = POLICIES
            .iter()
            .map(|p| p.status(HKEY_LOCAL_MACHINE))
            .collect();
    }

    pub fn show(&mut self, ui: &mut egui::Ui, enter: bool) {
        let colors = crate::ui::palette(ui);
        ui.horizontal(|ui| {
            if ui
                .button(localized!("Atualizar", "Refresh", "Actualizar"))
                .clicked()
                || enter
                || self.rows.is_empty()
            {
                self.refresh();
                self.note.clear();
                ui.ctx().request_repaint();
            }
            if !self.admin {
                ui.colored_label(
                    colors.violet,
                    localized!(
                        "O Windows pedirá autorização por alteração.",
                        "Windows will ask permission for each change.",
                        "Windows pedirá permiso para cada cambio."
                    ),
                );
            } else {
                ui.colored_label(
                    colors.accent,
                    localized!("Todas as contas", "All accounts", "Todas las cuentas"),
                );
            }
        });
        if !self.note.is_empty() {
            ui.label(&self.note);
        }
        egui::ScrollArea::vertical().id_salt("machine-policies").auto_shrink([false,false]).show(ui, |ui| {
            ui.weak(localized!("A edição do Windows pode limitar os efeitos. Políticas já configuradas ficam protegidas.","Windows edition may limit effects. Existing policies are protected.","La edición de Windows puede limitar los efectos. Se protegen las directivas existentes."));
            self.protections.warning(ui);
egui::CollapsingHeader::new(localized!("Segurança avançada • Proteções do Windows","Advanced security • Windows protections","Seguridad avanzada • Protecciones de Windows"))
.default_open(false).show(ui,|ui| self.protections.show(ui));
            crate::performance::section(ui,&localized!("Políticas do computador","Computer policies","Políticas del equipo"));
            for (i,(policy,status)) in POLICIES.iter().zip(&self.rows).enumerate(){
                frame(colors.card,14).corner_radius(16.).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(tr(policy.title)).font(bold(15.)));
                        match status {
                            Ok(Status::External)=>{ui.weak(localized!("Política existente","Existing policy","Directiva existente"));}
                            Err(err)=>{ui.colored_label(colors.danger,err.to_string());}
                            Ok(s)=>{
                                let label=action(*s);
                                if ui.add(button(&label,*s==Status::Available)).clicked(){
                                    self.pending=Some((i,*s));
                                }
                            }
                        }
                    });
                    ui.weak(tr(policy.note));
                });
            }
        });
        self.protections.confirm(ui);
        let Some((index, status)) = self.pending else {
            return;
        };
        let p = &POLICIES[index];
        let mut accepted = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("machine-confirm")).show(ui.ctx(), |ui| {
            ui.set_width(465.);
            ui.label(egui::RichText::new(tr(p.title)).font(bold(18.)));
            ui.colored_label(
                colors.accent,
                localized!(
                    "Afeta todas as contas deste computador.",
                    "Affects all accounts on this PC.",
                    "Afecta a todas las cuentas del equipo."
                ),
            );
            if status == Status::Available {
                ui.label(tr(p.note));
            }
            ui.small(format!(r"HKLM\{}\{}", p.path, p.name));
            if status == Status::Available {
                ui.label(format!("DWORD → {}", p.value));
            } else {
                ui.label(localized!(
                    "Voltar ao estado sem política definida.",
                    "Return to the unconfigured state.",
                    "Volver al estado sin directiva."
                ));
            }
            ui.horizontal(|ui| {
                cancel = ui.button(crate::l10n::t("Cancelar")).clicked();
                accepted = ui.add(button(&action(status), true)).clicked();
            });
        });
        if cancel || modal.should_close() {
            self.pending = None;
        } else if accepted {
            let result = if self.admin {
                p.commit(HKEY_LOCAL_MACHINE, status)
            } else {
                crate::admin::request(crate::admin::Task::Policy(index, status as u8)).map(|_| ())
            };
            self.note = match result {
                Ok(()) => localized!(
                    "Registro verificado. Pode ser necessário reiniciar.",
                    "Registry verified. You may need to restart.",
                    "Registro verificado. Puede ser necesario reiniciar."
                ),
                Err(err) => err.to_string(),
            };
            self.refresh();
        }
    }
}
pub(crate) fn run_policy(index: usize, s: u8) -> io::Result<()> {
    let policy = POLICIES.get(index).ok_or(io::ErrorKind::InvalidInput)?;
    let status = policy.status(HKEY_LOCAL_MACHINE)?;
    if status as u8 != s || status == Status::External {
        return Err(io::ErrorKind::InvalidData.into());
    }
    crate::admin::confirm(&format!(
        "{} • {}\n{}",
        action(status),
        tr(policy.title),
        tr(policy.note)
    ))?;
    policy.commit(HKEY_LOCAL_MACHINE, status)
}
fn action(s: Status) -> String {
    if s == Status::Available {
        localized!("Aplicar", "Apply", "Aplicar")
    } else {
        localized!("Restaurar", "Restore", "Restaurar")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policies_roundtrip_in_disposable_user_key() {
        let key = wide(&format!(
            r"Software\TRTweaks-PolicyTest-{}-{}",
            std::process::id(),
            getrandom::u64().unwrap()
        ));
        let mut root = null_mut();
        let mut created = 0;
        check(unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                0,
                null_mut(),
                REG_OPTION_NON_VOLATILE,
                KEY_ALL_ACCESS,
                null_mut(),
                &mut root,
                &mut created,
            )
        })
        .unwrap();
        assert_eq!(created, REG_CREATED_NEW_KEY);
        let check_changes = std::panic::catch_unwind(|| {
            protections::check_disposable_key(root);
            let mut names = std::collections::HashSet::new();
            for p in POLICIES {
                assert!(names.insert(p.name));
                assert_eq!(p.status(root).unwrap(), Status::Available);
                p.commit(root, Status::Available).unwrap();
                assert_eq!(p.status(root).unwrap(), Status::Applied);
                assert!(p.commit(root, Status::Available).is_err());
                p.commit(root, Status::Applied).unwrap();
                assert_eq!(p.status(root).unwrap(), Status::Available);
                write(root, p.path, p.name, None, Some(p.value)).unwrap();
                assert_eq!(p.status(root).unwrap(), Status::External);
                assert!(p.commit(root, Status::Applied).is_err());
                assert!(p.commit(root, Status::External).is_err());
                assert_eq!(read(root, p.path, p.name).unwrap(), Some(p.value));
                write(root, PREVIOUS_OWNER, p.name, None, Some(p.value)).unwrap();
                assert_eq!(p.status(root).unwrap(), Status::Applied);
                p.commit(root, Status::Applied).unwrap();
                assert_eq!(p.status(root).unwrap(), Status::Available);
            }
        });
        check(unsafe { RegCloseKey(root) }).unwrap();
        check(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) }).unwrap();
        check_changes.unwrap();
    }
}
