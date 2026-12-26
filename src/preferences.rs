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
        if self.path != s.path
            || self.name.to_lowercase() != s.name.to_lowercase()
            || self.applied != s.target()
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
    let restore = match std::fs::read(file) {
        Ok(bytes) => {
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
    v.as_ref().map_or_else(|| "∅".into(), ToString::to_string)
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
        ui.label(localized!("Apenas seu usuário • ∅ indica valor ausente. Algumas opções dependem da edição do Windows e de entrar novamente na conta.","Current user only • ∅ means missing. Some settings require a supported edition or signing in again.","Solo tu usuario • ∅ indica ausencia. Algunas opciones requieren una edición compatible o volver a iniciar sesión."));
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
                    (localized!("Interface", "Interface", "Interfaz"), 0..3),
                    (localized!("Jogos", "Games", "Juegos"), 5..8),
                    (localized!("Privacidade", "Privacy", "Privacidad"), 11..16),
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
            if !self.review && [0, 5, 8, 11].contains(&i) {
                ui.separator();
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
            ui.horizontal_wrapped(|ui| {
                let label = format!("{action}{}", setting.label());
                if self.review {
                    ui.label(label);
                } else {
                    ui.add_enabled(
                        r.restore.is_some() || r.current != dest,
                        egui::Checkbox::new(&mut self.selected[i], label),
                    );
                }
                ui.colored_label(
                    CYAN,
                    format!("{} → {}", display(&r.current), display(&dest)),
                );
            });
            let key = format!(r"HKCU\{}\{}", setting.path, setting.name);
            if self.review {
                ui.small(key);
            } else {
                ui.label(egui::RichText::new(setting.name).weak().small())
                    .on_hover_text(key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
const GPU_PATH: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
fn gpu_target(old: &State) -> io::Result<String> {
    let mut target = String::from("sGpuPreference=2;");
    match old {
        Some(Value::Text(text)) => {
            for option in text.split(';').filter(|o| !o.is_empty()) {
                if !option
                    .trim_start()
                    .to_ascii_lowercase()
                    .starts_with("gpupreference=")
                {
                    target.push_str(option);
                    target.push(';');
                }
            }
        }
        Some(_) => return Err(io::Error::other("Tipo incompatível")),
        None => {}
    }
    if target.encode_utf16().count() > 256 {
        return Err(io::Error::other("Valor longo"));
    }
    Ok(target)
}
fn gpu<'a>(name: &'a str, target: &'a str) -> Setting<'a> {
    Setting {
        path: GPU_PATH,
        name,
        target,
        labels: ["GPU"; 3],
    }
}
#[derive(Default)]
pub struct Game {
    path: String,
    preview: Option<(Row, String)>,
    message: String,
}
impl Game {
    fn prepare(&mut self) -> io::Result<()> {
        self.path = self.path.trim().trim_matches('"').to_string();
        let p = std::path::Path::new(&self.path);
        if !matches!(p.components().next(),Some(std::path::Component::Prefix(c)) if matches!(c.kind(),std::path::Prefix::Disk(_)))
            || !p.is_absolute()
            || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            || self.path.contains('\0')
        {
            return Err(io::Error::other("EXE local ?"));
        }
        let raw = gpu(&self.path, "s");
        let target = gpu_target(&raw.read()?)?;
        let row = read_row(&gpu(&self.path, &target))?;
        if row.restore.is_none() && !crate::cache::checked(p)?.is_file() {
            return Err(io::Error::other("EXE ?"));
        }
        self.preview = Some((row, target));
        Ok(())
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.label(localized!("Preferir GPU de alto desempenho para um jogo. Pode aumentar o consumo. Reinicie o jogo depois. Para desfazer, use o mesmo caminho.","Prefer high-performance GPU for one game. Power use may increase. Restart the game. Use the same path to undo.","Preferir GPU de alto rendimiento. Puede aumentar el consumo. Reinicia el juego. Usa la misma ruta para deshacer."));
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.path)
                    .desired_width(ui.available_width())
                    .hint_text(r"C:\Games\Game.exe"),
            )
            .changed()
        {
            self.preview = None;
            self.message.clear();
        }
        if ui.button(crate::l10n::t("Revisar")).clicked() {
            self.preview = None;
            self.message = self
                .prepare()
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
        }
        if let Some((row, target)) = &self.preview {
            let setting = gpu(&self.path, target);
            let dest = row
                .restore
                .clone()
                .unwrap_or_else(|| Some(setting.target()));
            ui.label(format!("{} → {}", display(&row.current), display(&dest)));
            let label = if row.restore.is_some() {
                localized!(
                    "Confirmar restauração",
                    "Confirm restore",
                    "Confirmar restauración"
                )
            } else {
                localized!(
                    "Confirmar preferência",
                    "Confirm preference",
                    "Confirmar preferencia"
                )
            };
            if ui
                .add_enabled(
                    row.restore.is_some() || row.current != dest,
                    button(&label, true),
                )
                .clicked()
            {
                self.message = match commit(&setting, row) {
                    Ok(()) => localized!("Valor verificado", "Value verified", "Valor verificado"),
                    Err(e) => e.to_string(),
                };
                self.preview = None;
            }
        }
        ui.label(&self.message);
    }
}
#[test]
fn preserve_gpu_options() {
    let value = Some(Value::Text(
        "SwapEffectUpgradeEnable=1;GpuPreference=1;".into(),
    ));
    assert_eq!(
        gpu_target(&value).unwrap(),
        "sGpuPreference=2;SwapEffectUpgradeEnable=1;"
    );
    assert_eq!(gpu_target(&None).unwrap(), "sGpuPreference=2;");
}
