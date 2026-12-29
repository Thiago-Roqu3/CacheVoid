//! Windows graphics preference for one local game. Never launch or modify the executable.
use super::*;
use std::path::Path;

pub(super) fn prefer(current: &str) -> io::Result<String> {
    if current.contains('\0') {
        return Err(incompatible());
    }
    let mut seen = false;
    let mut result = String::new();
    for part in current.split_inclusive(';') {
        let entry = part.trim_end_matches(';');
        let (key, value) = entry.split_once('=').unwrap_or((entry, ""));
        if key.trim().eq_ignore_ascii_case("GpuPreference") {
            if seen || !matches!(value.trim(), "0" | "1" | "2") {
                return Err(incompatible());
            }
            seen = true;
            result.push_str(&part.replacen(value.trim(), "2", 1));
        } else {
            result.push_str(part);
        }
    }
    if !seen {
        if !result.is_empty() && !result.ends_with(';') {
            result.push(';');
        }
        result.push_str("GpuPreference=2;");
    }
    if result.encode_utf16().count() >= MAX_UNITS {
        return Err(incompatible());
    }
    Ok(result)
}

fn valid(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() > 7
        && bytes[0].is_ascii_alphabetic()
        && &bytes[1..3] == b":\\"
        && path.encode_utf16().count() < MAX_UNITS
        && !path.chars().any(|c| c.is_control())
        && !path[3..].contains([':', '/', '*', '?', '"', '<', '>', '|'])
        && path[3..]
            .split('\\')
            .all(|p| !p.is_empty() && !p.ends_with(['.', ' ']))
        && Path::new(path)
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("exe"))
}
fn setting(path: &str) -> Setting<'_> {
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\DirectX\UserGpuPreferences",
        name: path,
        target: Target::GameGpu,
        labels: [""; 3],
    }
}
fn review(path: &str) -> io::Result<Row> {
    if !valid(path) {
        return Err(incompatible());
    }
    let row = read_row(&setting(path))?;
    // Recovery must still work if the game was moved or uninstalled.
    if row.restore.is_none() {
        let exe = Path::new(path);
        if !windows_build().is_some_and(|n| n >= 17134)
            || !crate::cache::disks()?
                .iter()
                .any(|root| exe.starts_with(root))
            || !exe.is_file()
        {
            return Err(io::Error::other(localized!(
                "Selecione um .exe local no Windows 10 1803 ou posterior.",
                "Select a local .exe on Windows 10 1803 or later.",
                "Selecciona un .exe local en Windows 10 1803 o posterior."
            )));
        }
    }
    Ok(row)
}

#[derive(Default)]
pub(crate) struct Panel {
    path: String,
    preview: Option<Row>,
    message: String,
}
impl Panel {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(localized!("GPU de alto desempenho por jogo","High-performance GPU per game","GPU de alto rendimiento por juego"), |ui| {
            ui.weak(localized!("Para PCs com mais de uma GPU. Cole o caminho do jogo, não o do iniciador. O Windows escolhe o adaptador e o consumo pode subir. Para restaurar, use o mesmo caminho.","For multi-GPU PCs. Paste the game path, not the launcher. Windows chooses the adapter and power draw may rise. Reuse the same path to restore.","Para equipos con varias GPU. Pega la ruta del juego, no la del lanzador. Windows elige el adaptador y puede aumentar el consumo. Usa la misma ruta para restaurar."));
            let input = ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(f32::INFINITY).hint_text(r"C:\Games\Game.exe"));
            if input.changed() {
                self.preview = None;
                self.message.clear();
            }
            let path = self.path.trim().trim_matches('"');
            if ui.add_enabled(!path.is_empty(), button(&localized!("Revisar preferência","Review preference","Revisar preferencia"),false)).clicked() {
                self.message.clear();
                self.preview = review(path).map_err(|err| self.message = err.to_string()).ok();
            }
            if let Some(row) = &self.preview {
                let restore = row.restore.is_some();
                ui.label(format!("{}  →  {}",display(&row.current),display(&row.dest)));
                if !restore && row.current == row.dest {
                    ui.weak(localized!("Alto desempenho já selecionado.","High performance is already selected.","Alto rendimiento ya seleccionado."));
                } else {
                    let caption = if restore {
                        localized!("Restaurar preferência original","Restore original preference","Restaurar preferencia original")
                    } else {
                        localized!("Salvar backup e preferir alto desempenho","Back up and prefer high performance","Respaldar y preferir alto rendimiento")
                    };
                    if ui.add(button(&caption,true)).clicked() {
                        self.message = match review(path).and_then(|live| {
                            if &live!=row {return Err(incompatible());}
                            commit(&setting(path),row)
                        }) {
                            Ok(()) => localized!("Preferência verificada. Reinicie o jogo e confira o mecanismo de GPU no Gerenciador de Tarefas.","Preference verified. Restart the game and check GPU engine in Task Manager.","Preferencia verificada. Reinicia el juego y comprueba el motor de GPU en el Administrador de tareas."),
                            Err(e) => e.to_string(),
                        };
                        self.preview=None;
                    }
                }
            }
            if !self.message.is_empty() { ui.label(&self.message); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_high_performance_token_changes() {
        assert_eq!(prefer("").unwrap(), "GpuPreference=2;");
        assert_eq!(
            prefer("AutoHDREnable=1").unwrap(),
            "AutoHDREnable=1;GpuPreference=2;"
        );
        let old = "X=3;gpupreference= 1 ;SwapEffectUpgradeEnable=0;";
        let new = prefer(old).unwrap();
        assert_eq!(new, "X=3;gpupreference= 2 ;SwapEffectUpgradeEnable=0;");
        assert_eq!(prefer(&new).unwrap(), new);
        for invalid in [
            "GpuPreference=-1;",
            "GpuPreference=2;GPUPREFERENCE=1",
            "GpuPreference",
            "a\0b",
            "GpuPreference=3",
        ] {
            assert!(prefer(invalid).is_err());
        }
        assert!(prefer(&"z".repeat(MAX_UNITS - 1)).is_err());
    }
    #[test]
    fn rejects_non_local_or_ambiguous_names() {
        assert!(valid(r"D:\Jogos\Ação 2\game.EXE"));
        for bad in [
            r"\\host\file.exe",
            r"file.exe",
            r"C:\a.exe:other.exe",
            r"C:\..\a.exe",
            r"C:\.exe",
            r"C:\d\a.lnk",
            r"\\?\D:\g.exe",
            "D:\\abc\0.exe",
        ] {
            assert!(!valid(bad));
        }
    }
    #[test]
    fn gpu_backup_roundtrip_and_conflict_in_isolated_key() -> io::Result<()> {
        let path = Box::leak(
            format!(
                r"Software\TRTweaksGpuTest-{}-{}",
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
            ..setting(r"D:\Games\fixture.exe")
        };
        for old in [
            None,
            Some(Value::Text("GpuPreference=1;AutoHDREnable=0;".into())),
        ] {
            if old.is_some() {
                s.write(&old)?;
            }
            let before = read_row(&s)?;
            commit(&s, &before)?;
            let undo = read_row(&s)?;
            assert_eq!(undo.restore, Some(old.clone()));
            assert_eq!(undo.current, before.dest);
            s.write(&Some(Value::Text("External=1;".into())))?;
            assert!(commit(&s, &undo).is_err());
            assert_eq!(s.read()?, Some(Value::Text("External=1;".into())));
            s.write(&undo.current)?;
            commit(&s, &undo)?;
            assert_eq!(s.read()?, old);
        }
        check(unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(path).as_ptr()) })
    }
}
