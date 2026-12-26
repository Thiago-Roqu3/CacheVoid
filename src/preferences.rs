use crate::{
    egui, library, localized,
    ui::{CYAN, button},
};
use serde::{Deserialize, Serialize};
use std::{io, os::windows::fs::OpenOptionsExt};
use windows_sys::Win32::System::Registry::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn check(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}
struct Setting<'a> {
    path: &'static str,
    name: &'a str,
    target: &'a str,
    labels: [&'static str; 3],
}
const SETTINGS: &[Setting] = &[
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        name: "EnableTransparency",
        target: "0",
        labels: [
            "Desligar transparência",
            "Disable transparency",
            "Desactivar transparencia",
        ],
    },
    Setting {
        path: r"Control Panel\Desktop\WindowMetrics",
        name: "MinAnimate",
        target: "s0",
        labels: [
            "Reduzir animação das janelas",
            "Reduce window animation",
            "Reducir animación de ventanas",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "TaskbarAnimations",
        target: "0",
        labels: [
            "Desligar animações da barra",
            "Disable taskbar animations",
            "Desactivar animaciones de la barra",
        ],
    },
    Setting {
        path: r"Control Panel\Desktop",
        name: "MenuShowDelay",
        target: "s0",
        labels: [
            "Abrir submenus sem atraso (0 ms)",
            "Open submenus without delay (0 ms)",
            "Abrir submenús sin demora (0 ms)",
        ],
    },
    Setting {
        path: r"Control Panel\Desktop",
        name: "DragFullWindows",
        target: "s0",
        labels: [
            "Mostrar só o contorno ao arrastar janelas",
            "Show only outlines while dragging windows",
            "Mostrar solo el contorno al arrastrar ventanas",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects",
        name: "VisualFXSetting",
        target: "2",
        labels: [
            "Preferir desempenho nos efeitos visuais",
            "Favor performance in visual effects",
            "Preferir rendimiento visual",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings",
        name: "TaskbarEndTask",
        target: "1",
        labels: [
            "Exibir Encerrar tarefa no Windows 11",
            "Show End task on Windows 11",
            "Mostrar Finalizar tarea en Windows 11",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        name: "AppCaptureEnabled",
        target: "0",
        labels: [
            "Desativar captura de jogos",
            "Disable game recording",
            "Desactivar grabación de juegos",
        ],
    },
    Setting {
        path: r"Software\Microsoft\GameBar",
        name: "UseNexusForGameBarEnabled",
        target: "0",
        labels: [
            "Desligar atalho do controle para Game Bar",
            "Disable controller Game Bar shortcut",
            "Desactivar acceso del mando a Game Bar",
        ],
    },
    Setting {
        path: r"Software\Microsoft\GameBar",
        name: "AutoGameModeEnabled",
        target: "1",
        labels: [
            "Ativar Modo de Jogo",
            "Enable Game Mode",
            "Activar Modo Juego",
        ],
    },
    Setting {
        path: r"Software\Microsoft\GameBar",
        name: "ShowStartupPanel",
        target: "0",
        labels: [
            "Ocultar painel inicial da Game Bar",
            "Hide Game Bar startup panel",
            "Ocultar panel inicial de Game Bar",
        ],
    },
    Setting {
        path: r"Control Panel\Mouse",
        name: "MouseSpeed",
        target: "s0",
        labels: [
            "Desligar aceleração do mouse",
            "Disable mouse acceleration",
            "Desactivar aceleración del ratón",
        ],
    },
    Setting {
        path: r"Control Panel\Keyboard",
        name: "KeyboardDelay",
        target: "s0",
        labels: [
            "Usar menor atraso de repetição",
            "Shortest key repeat delay",
            "Menor retraso de repetición",
        ],
    },
    Setting {
        path: r"Control Panel\Keyboard",
        name: "KeyboardSpeed",
        target: "s31",
        labels: [
            "Usar repetição rápida de teclas",
            "Fast key repeat",
            "Repetición rápida de teclas",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\Privacy",
        name: "TailoredExperiencesWithDiagnosticDataEnabled",
        target: "0",
        labels: [
            "Desativar personalização com dados de diagnóstico",
            "Disable personalization using diagnostic data",
            "Desactivar personalización con datos de diagnóstico",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
        name: "Enabled",
        target: "0",
        labels: [
            "Desligar ID de publicidade",
            "Disable advertising ID",
            "Desactivar ID de publicidad",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "SystemPaneSuggestionsEnabled",
        target: "0",
        labels: [
            "Ocultar sugestões do sistema",
            "Hide system suggestions",
            "Ocultar sugerencias",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "SilentInstalledAppsEnabled",
        target: "0",
        labels: [
            "Bloquear instalação de apps sugeridos",
            "Disable suggested app installs",
            "Evitar instalar apps sugeridas",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "RotatingLockScreenEnabled",
        target: "0",
        labels: [
            "Desligar rotação da tela de bloqueio",
            "Disable lock screen rotation",
            "Desactivar rotación del bloqueo",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "RotatingLockScreenOverlayEnabled",
        target: "0",
        labels: [
            "Ocultar dicas da tela de bloqueio",
            "Hide lock screen tips",
            "Ocultar consejos de bloqueo",
        ],
    },
    Setting {
        path: r"Software\Policies\Microsoft\Windows\Explorer",
        name: "HideRecommendedSection",
        target: "1",
        labels: [
            "Ocultar recomendações no Iniciar",
            "Hide Start recommendations",
            "Ocultar recomendaciones de Inicio",
        ],
    },
    Setting {
        path: r"Software\Policies\Microsoft\Windows\Explorer",
        name: "DisableSearchBoxSuggestions",
        target: "1",
        labels: [
            "Limitar sugestões online na busca",
            "Limit online search suggestions",
            "Limitar sugerencias en línea",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Office\16.0\Common\Telemetry",
        name: "EnableLogging",
        target: "0",
        labels: [
            "Desligar registro de telemetria do Office 16",
            "Disable Office 16 telemetry logging",
            "Desactivar registro de telemetría de Office 16",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Office\16.0\Common\Feedback",
        name: "Enabled",
        target: "0",
        labels: [
            "Desligar feedback do Office 16",
            "Disable Office 16 feedback",
            "Desactivar comentarios de Office 16",
        ],
    },
    Setting {
        path: r"Environment",
        name: "POWERSHELL_TELEMETRY_OPTOUT",
        target: "s1",
        labels: [
            "Recusar telemetria do PowerShell 7",
            "Opt out of PowerShell 7 telemetry",
            "Rechazar telemetría de PowerShell 7",
        ],
    },
    Setting {
        path: r"Software\Policies\Microsoft\Windows\WindowsCopilot",
        name: "TurnOffWindowsCopilot",
        target: "1",
        labels: [
            "Desativar integração antiga do Copilot",
            "Disable legacy Copilot integration",
            "Desactivar integración antigua de Copilot",
        ],
    },
    Setting {
        path: r"Software\Microsoft\Windows\CurrentVersion\Policies\Paint",
        name: "DisableCocreator",
        target: "1",
        labels: [
            "Desligar Cocreator no Paint",
            "Disable Paint Cocreator",
            "Desactivar Cocreator en Paint",
        ],
    },
];
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
enum Value {
    Number(u32),
    Text(String),
}
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Text(s) => write!(f, "{s:?}"),
        }
    }
}
type State = Option<Value>;
impl Setting<'_> {
    fn label(&self) -> &str {
        self.labels[usize::from(crate::l10n::language().min(2))]
    }
    fn target(&self) -> Value {
        if let Some(s) = self.target.strip_prefix('s') {
            Value::Text(s.into())
        } else {
            Value::Number(self.target.parse().unwrap())
        }
    }
    fn read(&self) -> io::Result<State> {
        let mut buf = [0u16; 256];
        let mut len = 512;
        let mut kind = 0;
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(self.path).as_ptr(),
                wide(self.name).as_ptr(),
                RRF_RT_REG_DWORD | RRF_RT_REG_SZ | RRF_NOEXPAND,
                &mut kind,
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if code == 2 {
            return Ok(None);
        }
        check(code)?;
        match kind {
            REG_DWORD if len == 4 => Ok(Some(Value::Number(
                u32::from(buf[0]) | (u32::from(buf[1]) << 16),
            ))),
            REG_SZ if len >= 2 && len % 2 == 0 => Ok(Some(Value::Text(
                String::from_utf16(&buf[..len as usize / 2 - 1]).map_err(io::Error::other)?,
            ))),
            _ => Err(io::Error::other("Formato incompatível")),
        }
    }
    fn write(&self, value: &State) -> io::Result<()> {
        let p = wide(self.path);
        let n = wide(self.name);
        let code = unsafe {
            match value {
                None => RegDeleteKeyValueW(HKEY_CURRENT_USER, p.as_ptr(), n.as_ptr()),
                Some(Value::Number(num)) => RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    p.as_ptr(),
                    n.as_ptr(),
                    REG_DWORD,
                    (num as *const u32).cast(),
                    4,
                ),
                Some(Value::Text(text)) => {
                    let data = wide(text);
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        p.as_ptr(),
                        n.as_ptr(),
                        REG_SZ,
                        data.as_ptr().cast(),
                        (data.len() * 2) as u32,
                    )
                }
            }
        };
        check(code)?;
        if &self.read()? != value {
            return Err(io::Error::other("Falha na verificação"));
        }
        Ok(())
    }
    fn file(&self) -> String {
        use sha2::{Digest, Sha256};
        let id = Sha256::digest(
            format!("{}\\{}", self.path, self.name)
                .to_lowercase()
                .as_bytes(),
        );
        format!("pref-{id:x}.json")
    }
}
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Backup {
    path: String,
    name: String,
    old: State,
    applied: Value,
}
impl Backup {
    fn validate(&self, s: &Setting, current: &State) -> io::Result<()> {
        // Permit restoring the previous release's delay only for this setting.
        let legacy_delay = s.path == r"Control Panel\Desktop"
            && s.name == "MenuShowDelay"
            && matches!(&self.applied, Value::Text(t) if t == "200");
        if self.path != s.path
            || !self.name.eq_ignore_ascii_case(s.name)
            || (!legacy_delay && self.applied != s.target())
            || matches!(&self.old, Some(Value::Text(t)) if t.contains('\0') || t.encode_utf16().count() >= 256)
        {
            return Err(io::Error::other("Backup incompatível"));
        }
        if current != &self.old && current.as_ref() != Some(&self.applied) {
            return Err(io::Error::other("Alterado fora do CacheVoid"));
        }
        Ok(())
    }
}
#[derive(PartialEq, Clone)]
struct Row {
    current: State,
    restore: Option<State>,
}
fn read_row(s: &Setting) -> io::Result<Row> {
    let current = s.read()?;
    let file = library::data(&s.file())?;
    let restore = match std::fs::File::open(file) {
        Ok(file) => {
            use std::io::Read;
            const LIMIT: u64 = 8192;
            let mut bytes = Vec::new();
            file.take(LIMIT + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > LIMIT {
                return Err(io::Error::other("Backup excede o tamanho permitido"));
            }
            let b: Backup = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
            b.validate(s, &current)?;
            Some(b.old)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    Ok(Row { current, restore })
}
fn commit(s: &Setting, preview: &Row) -> io::Result<()> {
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(library::data("preferences.lock")?)?;
    if &read_row(s)? != preview {
        return Err(io::Error::other("Revisão desatualizada"));
    }
    if let Some(old) = &preview.restore {
        if old != &preview.current {
            s.write(old)?
        }
        std::fs::remove_file(library::data(&s.file())?)?;
    } else {
        let target = s.target();
        if Some(&target) == preview.current.as_ref() {
            return Ok(());
        }
        let backup = Backup {
            path: s.path.into(),
            name: s.name.into(),
            old: preview.current.clone(),
            applied: target.clone(),
        };
        library::save(&s.file(), &backup)?;
        if s.read()? != preview.current {
            return Err(io::Error::other("Valor alterado durante a revisão"));
        }
        s.write(&Some(target))?;
    }
    Ok(())
}
#[derive(Default)]
pub struct Preferences {
    rows: Vec<io::Result<Row>>,
    selected: Vec<bool>,
    review: bool,
    report: Vec<String>,
}
fn display(v: &State) -> String {
    v.as_ref().map_or_else(
        || localized!("Ausente", "Missing", "Ausente"),
        ToString::to_string,
    )
}
impl Preferences {
    fn load(&mut self) {
        self.rows = SETTINGS.iter().map(read_row).collect();
        self.selected = vec![false; SETTINGS.len()];
        self.review = false;
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if self.rows.is_empty() {
            self.load()
        }
        ui.label(egui::RichText::new(localized!("Só para sua conta. Alguns ajustes dependem da edição do Windows e podem exigir novo login.","For your account only. Some settings depend on your Windows edition and may require signing in again.","Solo para tu cuenta. Algunos ajustes dependen de la edición de Windows y pueden requerir iniciar sesión de nuevo.")).color(crate::DIM));
        if !self.review {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(localized!("Atualizar", "Refresh", "Actualizar"))
                    .clicked()
                {
                    self.load();
                    self.report.clear();
                }
                for (label, range) in [
                    (localized!("Interface", "Interface", "Interfaz"), 0..5),
                    (localized!("Jogos", "Games", "Juegos"), 7..11),
                    (localized!("Privacidade", "Privacy", "Privacidad"), 14..20),
                    (
                        localized!("Selecionar tudo", "Select all", "Seleccionar todo"),
                        0..SETTINGS.len(),
                    ),
                ] {
                    if ui.button(label).clicked() {
                        for (i, row) in self.rows.iter().enumerate() {
                            self.selected[i] = range.contains(&i)
                                && row.as_ref().is_ok_and(|r| {
                                    r.restore.is_none() && r.current != Some(SETTINGS[i].target())
                                })
                        }
                    }
                }
                if ui
                    .button(localized!(
                        "Restaurar tudo",
                        "Restore all",
                        "Restaurar todo"
                    ))
                    .clicked()
                {
                    for (i, row) in self.rows.iter().enumerate() {
                        self.selected[i] = row.as_ref().is_ok_and(|r| r.restore.is_some())
                    }
                }
            });
        }
        let count = self.selected.iter().filter(|b| **b).count();
        let mut execute = false;
        ui.horizontal(|ui| {
            if self.review {
                if ui
                    .add(button(
                        &localized!(
                            "Confirmar mudanças ({count})",
                            "Confirm changes ({count})",
                            "Confirmar cambios ({count})"
                        ),
                        true,
                    ))
                    .clicked()
                {
                    execute = true
                }
                if ui.button(crate::l10n::t("Cancelar")).clicked() {
                    self.review = false
                }
            } else if ui
                .add_enabled(
                    count > 0,
                    button(
                        &localized!("Revisar ({count})", "Review ({count})", "Revisar ({count})"),
                        true,
                    ),
                )
                .clicked()
            {
                self.review = true;
                self.report.clear()
            }
        });
        if execute {
            let mut done = 0;
            for (i, row) in self.rows.iter().enumerate() {
                if self.selected[i]
                    && let Ok(r) = row
                {
                    match commit(&SETTINGS[i], r) {
                        Ok(()) => done += 1,
                        Err(e) => self.report.push(format!("{} • {e}", SETTINGS[i].label())),
                    }
                }
            }
            self.report.insert(
                0,
                localized!(
                    "{done} de {count} valores verificados",
                    "{done} of {count} values verified",
                    "{done} de {count} valores verificados"
                ),
            );
            self.load();
        }
        for msg in &self.report {
            ui.label(msg);
        }
        for (i, setting) in SETTINGS.iter().enumerate() {
            if self.review && !self.selected[i] {
                continue;
            }
            if !self.review {
                let title = match i {
                    0 => localized!("Interface", "Interface", "Interfaz"),
                    7 => localized!("Jogos", "Games", "Juegos"),
                    11 => localized!("Mouse e teclado", "Mouse and keyboard", "Ratón y teclado"),
                    14 => localized!("Privacidade", "Privacy", "Privacidad"),
                    20 => localized!(
                        "Windows e aplicativos",
                        "Windows and apps",
                        "Windows y aplicaciones"
                    ),
                    _ => String::new(),
                };
                if !title.is_empty() {
                    crate::performance::section(ui, &title);
                }
            }
            let Ok(r) = &self.rows[i] else {
                ui.weak(format!(
                    "{} • {}",
                    setting.label(),
                    self.rows[i].as_ref().err().unwrap()
                ));
                continue;
            };
            let dest = r.restore.clone().unwrap_or_else(|| Some(setting.target()));
            let action = if r.restore.is_some() {
                localized!("Restaurar • ", "Restore • ", "Restaurar • ")
            } else {
                String::new()
            };
            let key = format!(r"HKCU\{}\{}", setting.path, setting.name);
            crate::ui::frame(crate::ui::CARD, 10)
                .corner_radius(14.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let label = format!("{action}{}", setting.label());
                        if self.review {
                            ui.label(label);
                            ui.colored_label(
                                CYAN,
                                format!("{} → {}", display(&r.current), display(&dest)),
                            );
                        } else if r.restore.is_none() && r.current == dest {
                            ui.label(
                                egui::RichText::new("\u{e73e}")
                                    .font(crate::ui::icon(14.))
                                    .color(CYAN),
                            );
                            ui.label(label).on_hover_text(&key);
                            ui.weak(localized!("Já aplicado", "Already applied", "Ya aplicado"));
                        } else {
                            ui.checkbox(&mut self.selected[i], label)
                                .on_hover_text(format!(
                                    "{key}\n{} → {}",
                                    display(&r.current),
                                    display(&dest)
                                ));
                        }
                    });
                    if self.review {
                        ui.small(key);
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn added_preferences_use_windows_value_types() {
        for (name, target) in [
            ("MenuShowDelay", Value::Text("0".into())),
            ("DragFullWindows", Value::Text("0".into())),
            ("ShowStartupPanel", Value::Number(0)),
            (
                "TailoredExperiencesWithDiagnosticDataEnabled",
                Value::Number(0),
            ),
        ] {
            assert_eq!(
                SETTINGS.iter().find(|s| s.name == name).unwrap().target(),
                target
            );
        }
    }
    #[test]
    fn legacy_menu_backup_is_scoped_and_validated() {
        let menu = SETTINGS.iter().find(|s| s.name == "MenuShowDelay").unwrap();
        let mut backup = Backup {
            path: menu.path.into(),
            name: menu.name.into(),
            old: Some(Value::Text("400".into())),
            applied: Value::Text("200".into()),
        };
        let current = Some(backup.applied.clone());
        assert!(backup.validate(menu, &current).is_ok());
        assert!(backup.validate(menu, &Some(menu.target())).is_err());
        for invalid in ["1\0x".into(), "x".repeat(256)] {
            backup.old = Some(Value::Text(invalid));
            assert!(backup.validate(menu, &current).is_err());
        }
        backup.old = None;
        let drag = SETTINGS
            .iter()
            .find(|s| s.name == "DragFullWindows")
            .unwrap();
        backup.name = drag.name.into();
        assert!(backup.validate(drag, &current).is_err());
    }
    #[test]
    fn catalog_and_backups() {
        let mut keys = std::collections::HashSet::new();
        for s in SETTINGS {
            assert!(keys.insert(s.file().to_lowercase()));
            let b = Backup {
                path: s.path.into(),
                name: s.name.into(),
                old: None,
                applied: s.target(),
            };
            assert!(b.validate(s, &None).is_ok());
            assert!(b.validate(s, &Some(s.target())).is_ok());
            assert!(b.validate(s, &Some(Value::Number(991))).is_err());
            assert_eq!(
                serde_json::from_slice::<Backup>(&serde_json::to_vec(&b).unwrap()).unwrap(),
                b
            );
        }
    }
    #[test]
    fn isolated_registry_roundtrip() {
        let path = Box::leak(
            format!(
                r"Software\CacheVoidFixture-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            )
            .into_boxed_str(),
        );
        let s = Setting {
            path,
            name: "Test",
            labels: [""; 3],
            target: "0",
        };
        assert_eq!(s.read().unwrap(), None);
        for v in [
            Some(Value::Number(912345)),
            Some(Value::Text("á".into())),
            None,
        ] {
            s.write(&v).unwrap();
            assert_eq!(s.read().unwrap(), v)
        }
        for old in [None, Some(Value::Number(7))] {
            if old.is_some() {
                s.write(&old).unwrap();
            }
            let preview = read_row(&s).unwrap();
            commit(&s, &preview).unwrap();
            assert!(commit(&s, &preview).is_err());
            let undo = read_row(&s).unwrap();
            assert_eq!(undo.restore, Some(old.clone()));
            assert_eq!(undo.current, Some(Value::Number(0)));
            commit(&s, &undo).unwrap();
            assert_eq!(s.read().unwrap(), old);
        }
        check(unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(path).as_ptr()) }).unwrap();
    }
}
