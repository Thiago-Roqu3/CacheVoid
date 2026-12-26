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
mod catalog;
mod system;
use catalog::{Group, SETTINGS};

#[derive(Clone, Copy)]
enum Target {
    Number(u32),
    Text(&'static str),
    Shortcut,
    Windowed,
}

struct Setting<'a> {
    group: Group,
    path: &'static str,
    name: &'a str,
    target: Target,
    labels: [&'static str; 3],
}

const MAX_UNITS: usize = 2048;
fn incompatible() -> io::Error {
    io::Error::other(localized!(
        "Formato incompatível",
        "Unsupported format",
        "Formato incompatible"
    ))
}

fn windowed(value: &str) -> io::Result<String> {
    // DirectX stores several independent preferences in one REG_SZ.
    let mut result = String::new();
    let mut seen = false;
    for part in value.split_inclusive(';') {
        let entry = part.trim_end_matches(';');
        if let Some((key, v)) = entry.split_once('=')
            && key.trim().eq_ignore_ascii_case("SwapEffectUpgradeEnable")
        {
            if seen || !matches!(v.trim(), "0" | "1") {
                return Err(incompatible());
            }
            seen = true;
            result.push_str(&part.replacen(v.trim(), "1", 1));
        } else {
            result.push_str(part);
        }
    }
    if !seen {
        if !result.is_empty() && !result.ends_with(';') {
            result.push(';');
        }
        result.push_str("SwapEffectUpgradeEnable=1;");
    }
    if result.encode_utf16().count() >= MAX_UNITS {
        return Err(incompatible());
    }
    Ok(result)
}

fn windows_11() -> bool {
    let mut build = [0u16; 16];
    let mut len = std::mem::size_of_val(&build) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows_sys::w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            windows_sys::w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            build.as_mut_ptr().cast(),
            &mut len,
        )
    };
    code == 0
        && String::from_utf16_lossy(&build)
            .trim_matches('\0')
            .parse::<u32>()
            .is_ok_and(|n| n >= 22000)
}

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
    fn target(&self, current: &State) -> io::Result<Value> {
        match (self.target, current) {
            (Target::Number(n), _) => Ok(Value::Number(n)),
            (Target::Text(s), _) => Ok(Value::Text(s.into())),
            (Target::Shortcut, Some(Value::Text(flags))) => {
                let flags = flags.parse::<u32>().map_err(|_| incompatible())?;
                // The hotkey bit is shared by StickyKeys, ToggleKeys and FilterKeys.
                Ok(Value::Text((flags & !4).to_string()))
            }
            (Target::Windowed, None) => windowed("").map(Value::Text),
            (Target::Windowed, Some(Value::Text(s))) => windowed(s).map(Value::Text),
            _ => Err(incompatible()),
        }
    }
    fn matches(&self, q: &str) -> bool {
        q.is_empty()
            || self.label().to_lowercase().contains(q)
            || self.name.to_lowercase().contains(q)
            || self.group.label().to_lowercase().contains(q)
    }
    fn manual(&self) -> bool {
        matches!(self.target, Target::Shortcut | Target::Windowed) || self.name == "FolderType"
    }
    fn read(&self) -> io::Result<State> {
        let mut buf = [0u16; MAX_UNITS];
        let mut len = std::mem::size_of_val(&buf) as u32;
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
            REG_SZ if len >= 2 && len.is_multiple_of(2) => Ok(Some(Value::Text(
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
        let id = crate::sha256_hex(
            format!("{}\\{}", self.path, self.name)
                .to_lowercase()
                .as_bytes(),
        );
        format!("pref-{id}.json")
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
            || (!legacy_delay && self.applied != s.target(&self.old)?)
            || matches!(&self.old, Some(Value::Text(t)) if t.contains('\0') || t.encode_utf16().count() >= MAX_UNITS)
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
    dest: State,
}
fn read_row(s: &Setting) -> io::Result<Row> {
    let current = s.read()?;
    let restore = match library::load_optional::<Backup>(&s.file(), 32768)? {
        Some(b) => {
            b.validate(s, &current)?;
            Some(b.old)
        }
        None => None,
    };
    let dest = if let Some(previous) = &restore {
        previous.clone()
    } else {
        if matches!(s.target, Target::Windowed) && !windows_11() {
            return Err(io::Error::other(localized!(
                "Requer Windows 11",
                "Requires Windows 11",
                "Requiere Windows 11"
            )));
        }
        Some(s.target(&current)?)
    };
    Ok(Row {
        current,
        restore,
        dest,
    })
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
        let target = s.target(&preview.current)?;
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

fn starts_group(i: usize) -> bool {
    i == 0 || SETTINGS[i].group != SETTINGS[i - 1].group
}

#[derive(Clone, Copy)]
enum Preset {
    Light,
    Gaming,
    Privacy,
}
impl Preset {
    fn label(self) -> String {
        match self {
            Self::Light => localized!("PC leve", "Lightweight PC", "PC ligero"),
            Self::Gaming => {
                localized!("Jogos e resposta", "Gaming and input", "Juegos y respuesta")
            }
            Self::Privacy => {
                localized!("Menos sugestões", "Fewer suggestions", "Menos sugerencias")
            }
        }
    }
    fn includes(self, setting: &Setting) -> bool {
        match self {
            Self::Light => {
                setting.group == Group::Interface && setting.name != "TaskbarEndTask"
                    || matches!(
                        setting.name,
                        "SilentInstalledAppsEnabled" | "AppCaptureEnabled" | "ShowStartupPanel"
                    )
            }
            Self::Gaming => {
                setting.group == Group::Games
                    || matches!(
                        setting.name,
                        "MouseSpeed"
                            | "MouseThreshold1"
                            | "MouseThreshold2"
                            | "KeyboardDelay"
                            | "KeyboardSpeed"
                            | "MenuShowDelay"
                    )
            }
            Self::Privacy => {
                setting.group == Group::Privacy
                    || matches!(
                        setting.name,
                        "HideRecommendedSection"
                            | "DisableSearchBoxSuggestions"
                            | "POWERSHELL_TELEMETRY_OPTOUT"
                    )
            }
        }
    }
}
#[derive(Default)]
pub struct Preferences {
    computer: bool,
    policies: system::Panel,
    query: String,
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
        let previous = self.computer;
        let old_query = self.query.clone();
        if !self.review {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(13., 6.);
                crate::ui::motion::choice(
                    ui,
                    &mut self.computer,
                    false,
                    localized!("Minha conta", "My account", "Mi cuenta"),
                );
                crate::ui::motion::choice(
                    ui,
                    &mut self.computer,
                    true,
                    localized!("Computador", "Computer", "Equipo"),
                );
                if !self.computer {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .desired_width(220.)
                            .margin(egui::Margin::symmetric(12, 6))
                            .hint_text(localized!(
                                "Buscar ajuste",
                                "Find setting",
                                "Buscar ajuste"
                            )),
                    );
                    if !self.query.is_empty() && ui.small_button("×").clicked() {
                        self.query.clear();
                    }
                }
            });
        }
        crate::ui::motion::reveal(ui, "settings-scope", self.computer);
        if self.computer {
            return self.policies.show(ui, previous != self.computer);
        }
        if self.rows.is_empty() {
            self.load()
        }

        let was_review = self.review;
        let mut execute = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(12., 7.);
            if !self.review {
                if ui
                    .button(localized!("Atualizar", "Refresh", "Actualizar"))
                    .clicked()
                {
                    self.load();
                    self.report.clear();
                }
                ui.menu_button(localized!("Perfis…", "Presets…", "Perfiles…"), |ui| {
                    for preset in [Preset::Light, Preset::Gaming, Preset::Privacy] {
                        if ui.button(preset.label()).clicked() {
                            self.query.clear();
                            self.select(|s| preset.includes(s), false);
                            ui.close();
                        }
                    }
                });
                ui.menu_button(localized!("Grupo…", "Group…", "Grupo…"), |ui| {
                    for (i, s) in SETTINGS.iter().enumerate() {
                        if starts_group(i) && ui.button(s.group.label()).clicked() {
                            self.query.clear();
                            self.select(|item| item.group == s.group, false);
                            ui.close();
                        }
                    }
                });
                if ui
                    .button(localized!(
                        "Selecionar tudo",
                        "Select all",
                        "Seleccionar todo"
                    ))
                    .clicked()
                {
                    self.select(|_| true, false);
                }
                if ui
                    .button(localized!(
                        "Restaurar tudo",
                        "Restore all",
                        "Restaurar todo"
                    ))
                    .clicked()
                {
                    self.select(|_| true, true);
                }
            }
        });
        let count = self.selected.iter().filter(|b| **b).count();
        crate::ui::frame(egui::Color32::from_rgb(15, 24, 30), 10)
            .corner_radius(16.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().button_padding = egui::vec2(13., 6.);
                    let text = if self.review {
                        localized!(
                            "Confira as mudanças",
                            "Review changes",
                            "Revisa los cambios"
                        )
                    } else {
                        localized!(
                            "{count} selecionados",
                            "{count} selected",
                            "{count} seleccionados"
                        )
                    };
                    ui.label(
                        egui::RichText::new(text)
                            .font(crate::ui::bold(15.))
                            .color(CYAN),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.review {
                            execute = ui
                                .add(button(
                                    &localized!(
                                        "Confirmar ({count})",
                                        "Confirm ({count})",
                                        "Confirmar ({count})"
                                    ),
                                    true,
                                ))
                                .clicked();
                            if ui.button(crate::l10n::t("Cancelar")).clicked() {
                                self.review = false;
                            }
                        } else {
                            if ui
                                .add_enabled(
                                    count > 0,
                                    button(&localized!("Revisar", "Review", "Revisar"), true),
                                )
                                .clicked()
                            {
                                self.review = true;
                                self.report.clear();
                            }
                            if ui
                                .add_enabled(
                                    count > 0,
                                    egui::Button::new(localized!(
                                        "Desmarcar",
                                        "Clear selection",
                                        "Desmarcar"
                                    )),
                                )
                                .clicked()
                            {
                                self.selected.fill(false);
                            }
                        }
                    });
                });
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

        let mut area = egui::ScrollArea::vertical()
            .id_salt(("tweaks", self.review))
            .auto_shrink([false, false]);
        if execute || (self.review && !was_review) || old_query != self.query {
            area = area.vertical_scroll_offset(0.);
        }
        area.show(ui, |ui| self.list(ui));
    }

    fn select(&mut self, include: impl Fn(&Setting) -> bool, restore: bool) {
        let q = self.query.trim().to_lowercase();
        for (i, row) in self.rows.iter().enumerate() {
            let s = &SETTINGS[i];
            if !s.matches(&q) {
                continue;
            }
            self.selected[i] = include(s)
                && row.as_ref().is_ok_and(|r| {
                    if restore {
                        r.restore.is_some()
                    } else {
                        !s.manual() && r.restore.is_none() && r.current != r.dest
                    }
                });
        }
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        for msg in &self.report {
            ui.label(msg);
        }
        let q = self.query.trim().to_lowercase();
        if !self.review {
            ui.weak(localized!(
                "Seleção em lote inclui os itens visíveis, exceto os manuais. Alguns ajustes exigem novo login.",
                "Bulk selection includes visible items except manual ones. Some settings require signing in again.",
                "La selección por lote incluye los elementos visibles salvo los manuales. Algunos cambios requieren volver a iniciar sesión."
            ));
        }
        let mut last = None;
        for (i, setting) in SETTINGS.iter().enumerate() {
            let hidden = if self.review {
                !self.selected[i]
            } else {
                !setting.matches(&q)
            };
            if hidden {
                continue;
            }
            if last != Some(setting.group) {
                crate::performance::section(ui, setting.group.label());
                last = Some(setting.group);
            }
            let Ok(r) = &self.rows[i] else {
                ui.weak(format!(
                    "{} • {}",
                    setting.label(),
                    self.rows[i].as_ref().err().unwrap()
                ));
                continue;
            };
            let dest = &r.dest;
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
                                format!("{} → {}", display(&r.current), display(dest)),
                            );
                        } else if r.restore.is_none() && &r.current == dest {
                            ui.label(
                                egui::RichText::new("\u{e73e}")
                                    .font(crate::ui::icon(14.))
                                    .color(CYAN),
                            );
                            ui.label(label).on_hover_text(&key);
                            ui.weak(localized!("Já aplicado", "Already applied", "Ya aplicado"));
                        } else {
                            if setting.manual() && r.restore.is_none() {
                                ui.colored_label(crate::ui::IRIS, "Manual");
                            }
                            ui.checkbox(&mut self.selected[i], label)
                                .on_hover_text(format!(
                                    "{key}\n{} → {}",
                                    display(&r.current),
                                    display(dest)
                                ));
                        }
                    });
                    if self.review {
                        ui.small(key);
                    }
                });
        }
        if last.is_none() {
            ui.weak(crate::l10n::t("Nenhum resultado para este filtro."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions_stay_visible_and_interface_matches_section() {
        let mut prefs = Preferences {
            rows: SETTINGS
                .iter()
                .map(|_| {
                    Ok(Row {
                        current: None,
                        restore: None,
                        dest: Some(Value::Number(1)),
                    })
                })
                .collect(),
            selected: vec![false; SETTINGS.len()],
            ..Default::default()
        };
        prefs.select(|s| s.group == Group::Interface, false);
        assert_eq!(prefs.selected.iter().filter(|v| **v).count(), 10);
        let label = localized!("Revisar", "Review", "Revisar");
        crate::ui::assert_sticky(
            |ui| prefs.show(ui),
            &label,
            SETTINGS.last().unwrap().label(),
        );
    }
    #[test]
    fn shared_preferences_preserve_unrelated_options() {
        let data = "AutoHDREnable=1;SwapEffectUpgradeEnable=0;VRROptimizeEnable=0;";
        assert_eq!(
            windowed(data).unwrap(),
            data.replace("UpgradeEnable=0", "UpgradeEnable=1")
        );
        assert!(windowed("SwapEffectUpgradeEnable=0;SwapEffectUpgradeEnable=1;").is_err());
        assert_eq!(
            windowed("Other=0").unwrap(),
            "Other=0;SwapEffectUpgradeEnable=1;"
        );
        for s in SETTINGS
            .iter()
            .filter(|s| matches!(s.target, Target::Shortcut))
        {
            for flags in [510u32, 511, 126, 62, 0] {
                assert_eq!(
                    s.target(&Some(Value::Text(flags.to_string()))).unwrap(),
                    Value::Text((flags & !4).to_string())
                );
            }
            assert!(s.manual() && s.target(&None).is_err());
        }
    }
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
                SETTINGS
                    .iter()
                    .find(|s| s.name == name)
                    .unwrap()
                    .target(&None)
                    .unwrap(),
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
        assert!(
            backup
                .validate(menu, &Some(menu.target(&None).unwrap()))
                .is_err()
        );
        for invalid in ["1\0x".into(), "x".repeat(MAX_UNITS)] {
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
            let old = matches!(s.target, Target::Shortcut).then(|| Value::Text("510".into()));
            let applied = s.target(&old).unwrap();
            let b = Backup {
                path: s.path.into(),
                name: s.name.into(),
                old: old.clone(),
                applied: applied.clone(),
            };
            assert!(b.validate(s, &old).is_ok());
            assert!(b.validate(s, &Some(applied)).is_ok());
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
            target: Target::Number(0),
            group: Group::Interface,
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
