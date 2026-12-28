//! User-initiated, per-process adjustment. Never launch a detected executable.
use super::*;
use crate::{localized as tr, ui::button};
use std::{
    io,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
};
use windows_sys::Win32::System::Threading::*;

const DETECT: &str = r#"
$known=@{}
Get-ChildItem -LiteralPath 'HKCU:\System\GameConfigStore\Children' -ErrorAction SilentlyContinue | ForEach-Object {
    $path=$_.GetValue('MatchedExeFullPath')
    if ($path) { $known[$path]=$true }
}
$games=@(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.SessionId -eq [Diagnostics.Process]::GetCurrentProcess().SessionId } | ForEach-Object {
    $path=$null
    try { $path=$_.Path } catch {}
    if ($path -and ($known.ContainsKey($path) -or $path -match '\\steamapps\\common\\') -and
        !$path.StartsWith($env:SystemRoot+'\',[StringComparison]::OrdinalIgnoreCase) -and $_.Name -notin @('TRTweaks','CacheVoid')) {
        @{pid=[uint32]$_.Id; path=$path}
    }
})
ConvertTo-Json -InputObject $games -Compress
"#;

#[derive(serde::Deserialize, Clone)]
struct Game {
    pid: u32,
    path: PathBuf,
}
impl Game {
    fn label(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}
fn detect() -> io::Result<Vec<Game>> {
    let mut list: Vec<Game> = serde_json::from_str(&crate::shell::run(DETECT)?)?;
    list.retain(|g| {
        g.pid != std::process::id()
            && g.path.is_absolute()
            && g.path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    });
    list.sort_by_key(|g| g.label());
    Ok(list)
}

struct Session {
    handle: OwnedHandle,
    game: Game,
}
impl Session {
    fn begin(game: Game) -> io::Result<Self> {
        let raw = unsafe {
            OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                game.pid,
            )
        };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // A handle pins the process identity even if Windows later reuses the PID.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut path = vec![0u16; 32768];
        let mut n = path.len() as u32;
        if unsafe { QueryFullProcessImageNameW(raw, 0, path.as_mut_ptr(), &mut n) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let current = std::ffi::OsString::from_wide(&path[..n as usize]);
        if !game.path.as_os_str().eq_ignore_ascii_case(&current)
            || unsafe { GetPriorityClass(raw) } != NORMAL_PRIORITY_CLASS
        {
            return Err(io::Error::other(tr!(
                "O processo mudou ou já usa outra prioridade.",
                "Process changed or already uses a different priority.",
                "El proceso cambió o ya usa otra prioridad."
            )));
        }
        if unsafe { SetPriorityClass(raw, ABOVE_NORMAL_PRIORITY_CLASS) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let session = Self { handle, game };
        if !session.active() {
            return Err(io::Error::other(tr!(
                "Prioridade não confirmada.",
                "Priority not verified.",
                "Prioridad sin confirmar."
            )));
        }
        Ok(session)
    }
    fn active(&self) -> bool {
        let h = self.handle.as_raw_handle();
        let mut code = 0;
        unsafe {
            GetExitCodeProcess(h, &mut code) != 0
                && code == 259
                && GetPriorityClass(h) == ABOVE_NORMAL_PRIORITY_CLASS
        }
    }
    fn restore(&self) -> io::Result<()> {
        if self.active()
            && unsafe { SetPriorityClass(self.handle.as_raw_handle(), NORMAL_PRIORITY_CLASS) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[derive(Default)]
pub(super) struct Panel {
    list: Vec<Game>,
    pending: Option<Game>,
    running: Option<Session>,
    job: Option<std::thread::JoinHandle<io::Result<Vec<Game>>>>,
    note: String,
}
impl Panel {
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            match self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Windows")))
            {
                Ok(v) => {
                    if v.is_empty() {
                        self.note = tr!(
                            "Nenhum jogo reconhecido com janela aberta.",
                            "No recognized game window found.",
                            "No se encontró una ventana de juego."
                        );
                    }
                    self.list = v;
                }
                Err(e) => self.note = e.to_string(),
            }
        }
        if let Some(s) = &self.running {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            if !s.active() {
                self.running = None;
                self.note = tr!(
                    "Processo encerrado ou prioridade alterada.",
                    "Process closed or priority changed.",
                    "Proceso cerrado o prioridad modificada."
                );
            }
        }
        card(
            ui,
            &tr!("Prioridade do jogo", "Game priority", "Prioridad del juego"),
            |ui| {
                if let Some(s) = &self.running {
                    ui.colored_label(
                        colors.accent,
                        tr!(
                            "{} · Acima do normal",
                            "{} · Above normal",
                            "{} · Superior a normal",
                            s.game.label()
                        ),
                    );
                    if ui
                        .add(button(
                            &tr!(
                                "Restaurar prioridade",
                                "Restore priority",
                                "Restaurar prioridad"
                            ),
                            false,
                        ))
                        .clicked()
                    {
                        match s.restore() {
                            Ok(()) => self.running = None,
                            Err(e) => self.note = e.to_string(),
                        }
                    }
                } else if let Some(game) = self.pending.clone() {
                    ui.label(format!("{}   ·   PID {}", game.label(), game.pid));
                    ui.weak(game.path.display().to_string());
                    ui.label(tr!("Normal → Acima do normal. Pode afetar áudio e outros apps. A prioridade volta ao normal ao encerrar o TR Tweaks normalmente ou ao restaurar aqui.","Normal → Above normal. May affect audio or other apps. Restore here or exit TR Tweaks normally.","Normal → Superior a normal. Puede afectar al audio. Restaura aquí o cierra TR Tweaks normalmente."));
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(button(&tr!("Confirmar", "Confirm", "Confirmar"), true))
                            .clicked()
                        {
                            self.pending = None;
                            self.note.clear();
                            match Session::begin(game) {
                                Ok(s) => {
                                    self.running = Some(s);
                                    self.list.clear();
                                }
                                Err(e) => self.note = e.to_string(),
                            }
                        }
                        if ui.button(crate::l10n::t("Cancelar")).clicked() {
                            self.pending = None;
                        }
                    });
                } else {
                    ui.weak(tr!("Abra o jogo e procure janelas reconhecidas pelo Windows ou na pasta Steam. Teste em Comparar antes de decidir.","Open your game and find windows recognized by Windows or in Steam folders. Measure in Compare.","Abre el juego y busca ventanas reconocidas por Windows o en Steam. Mide en Comparar."));
                    if self.job.is_some() {
                        ui.label(tr!("Procurando…", "Searching…", "Buscando…"));
                        ui.ctx().request_repaint_after(Duration::from_millis(150));
                    } else if ui
                        .button(tr!(
                            "Procurar jogos abertos",
                            "Find running games",
                            "Buscar juegos abiertos"
                        ))
                        .clicked()
                    {
                        self.job = Some(std::thread::spawn(detect));
                        self.list.clear();
                        self.note.clear();
                        ui.ctx().request_repaint();
                    }
                    for g in &self.list {
                        if ui
                            .button(format!("{}   ·   PID {}", g.label(), g.pid))
                            .clicked()
                        {
                            self.pending = Some(g.clone());
                        }
                    }
                }
                if !self.note.is_empty() {
                    ui.weak(&self.note);
                }
            },
        );
    }
}

#[test]
fn only_changes_exact_child_and_restores() {
    use std::os::windows::process::CommandExt;
    let path = system_file("ping.exe").unwrap();
    let mut child = std::process::Command::new(&path)
        .args(["-n", "8", "127.0.0.1"])
        .creation_flags(CREATE_NO_WINDOW | NORMAL_PRIORITY_CLASS)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    assert!(
        Session::begin(Game {
            pid,
            path: path.with_file_name("wrong.exe")
        })
        .is_err()
    );
    let game = Game { pid, path };
    let session = Session::begin(game.clone()).unwrap();
    assert!(Session::begin(game.clone()).is_err());
    assert!(session.active());
    drop(session);
    assert_eq!(
        unsafe { GetPriorityClass(child.as_raw_handle()) },
        NORMAL_PRIORITY_CLASS
    );
    let session = Session::begin(game).unwrap();
    assert_ne!(
        unsafe { SetPriorityClass(child.as_raw_handle(), BELOW_NORMAL_PRIORITY_CLASS) },
        0
    );
    drop(session);
    assert_eq!(
        unsafe { GetPriorityClass(child.as_raw_handle()) },
        BELOW_NORMAL_PRIORITY_CLASS
    );
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
#[ignore = "Read current game windows only"]
fn local_games() {
    let _ = detect().unwrap();
}
