//! The UI owns preferences. The elevated worker receives only a bounded
//! stage and identity, never a path or an arbitrary clock, and measures again.
use super::*;
use serde::{Deserialize, Serialize};
const FILE: &str = "gpu-profiles.json";
const MAX: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::performance::gpu) struct Device {
    pub key: String,
    driver: u64,
}
impl Device {
    pub(in crate::performance::gpu) fn read(board: &Board) -> Result<Self> {
        unsafe extern "C" {
            fn tr_profile_device(
                bus: u32,
                slot: u32,
                vendor: u32,
                key: *mut u16,
                version: *mut u64,
            ) -> i32;
        }
        let mut path = [0u16; 1024];
        let mut driver = 0;
        if unsafe {
            tr_profile_device(
                board.bus,
                board.slot,
                board.vendor(),
                path.as_mut_ptr(),
                &mut driver,
            )
        } != 1
            || driver == 0
        {
            return Err(Error::other(
                "GPU • identificação ou versão do driver indisponível",
            ));
        }
        let (prefix, identity) = if board.uuid.starts_with("GPU-") {
            ("GPU-", board.uuid.clone())
        } else {
            let n = path
                .iter()
                .position(|&u| u == 0)
                .filter(|&n| n > 0)
                .ok_or(io::ErrorKind::InvalidData)?;
            let id = String::from_utf16(&path[..n]).map_err(Error::other)?;
            (
                if board.uuid.starts_with("IGCL-") {
                    "IGCL-"
                } else {
                    "ADLX-"
                },
                id,
            )
        };
        Ok(Self {
            key: format!("{prefix}{}", admin::fingerprint(&(identity, &board.name))?),
            driver,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Replay {
    pub(super) device: Device,
    combined: bool,
    bytes: bool,
    // Prefix of the driver's schedule ending at the confirmed winner.
    levels: Vec<u32>,
}
impl Replay {
    pub(super) fn mode(&self) -> Mode {
        if self.combined {
            Mode::Combined
        } else {
            Mode::Efficiency
        }
    }
    pub(super) fn valid(&self) -> bool {
        let key = &self.device.key;
        let id = ["GPU-", "ADLX-", "IGCL-"]
            .iter()
            .find_map(|p| key.strip_prefix(p));
        self.device.driver != 0
            && id.is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            && (!self.bytes || (self.combined && key.starts_with("IGCL-")))
            && (2..=STEPS + 1).contains(&self.levels.len())
            && self.levels[0] <= 2_000_000
            && (!key.starts_with("ADLX-") || self.levels[0] == 100)
            && self.levels.windows(2).all(|v| v[0] > v[1])
            && self.levels.last().unwrap() * 5 >= self.levels[0] * 4
    }
    fn check(&self, device: &Device, mode: Mode, bytes: bool, levels: &[u32]) -> Result<usize> {
        if !self.valid()
            || &self.device != device
            || self.mode() != mode
            || self.bytes != bytes
            || !levels.starts_with(&self.levels)
        {
            return Err(Error::other(
                "GPU, driver ou faixa alterada. Execute uma nova varredura.",
            ));
        }
        Ok(self.levels.len() - 1)
    }
    pub(super) fn chosen(
        device: Device,
        mode: Mode,
        bytes: bool,
        levels: &[u32],
        stage: usize,
    ) -> Result<Self> {
        let p = Self {
            device,
            combined: mode == Mode::Combined,
            bytes: mode == Mode::Combined && bytes,
            levels: levels.get(..=stage).ok_or_else(changed)?.to_vec(),
        };
        if p.valid() && mode == p.mode() {
            Ok(p)
        } else {
            Err(changed())
        }
    }
    fn summary(&self) -> String {
        let stage = (self.levels.len() - 1) as i32 * STEP;
        let cap = self.levels.last().unwrap();
        let amd = self.device.key.starts_with("ADLX-");
        let power = if amd {
            format!("{cap}%")
        } else {
            format!("{:.1} W", *cap as f64 / 1000.)
        };
        if !self.combined {
            return format!("{} • {power}", super::super::mode_name(Mode::Efficiency));
        }
        let mem = if amd {
            format!("VRAM +{stage} MHz")
        } else {
            setting(
                Mode::Memory,
                stage,
                self.device.key.starts_with("IGCL-"),
                self.bytes,
            )
        };
        format!("GPU +{stage} MHz • {mem} • {power}")
    }
}
impl Worker {
    pub(in crate::performance::gpu) fn matches(
        &self,
        uuid: &str,
        requested: &str,
        device: impl FnOnce() -> Option<Device>,
    ) -> bool {
        match &self.replay {
            Some(p) => p.device.key == requested && device().as_ref() == Some(&p.device),
            None => uuid == requested,
        }
    }
    pub(super) fn verify_replay(
        &self,
        board: &Board,
        mode: Mode,
        bytes: bool,
        levels: &[u32],
    ) -> Result<usize> {
        if let Some(p) = &self.replay {
            p.check(&Device::read(board)?, mode, bytes, levels)
        } else {
            Ok(levels.len() - 1)
        }
    }
    pub(super) fn replay_notice(&self) -> String {
        let Some(p) = &self.replay else {
            return String::new();
        };
        format!(
            "Perfil salvo • {}\nO teste só manterá o perfil se o ganho for confirmado novamente.\n",
            p.summary()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    name: String,
    target: Replay,
    startup: bool,
    suspended: bool,
}
fn validate(rows: &[Saved]) -> Result<()> {
    if rows.len() > MAX
        || rows.iter().enumerate().any(|(i, r)| {
            !r.target.valid()
                || r.name.is_empty()
                || r.name.len() > 512
                || r.name.chars().any(char::is_control)
                || rows[..i]
                    .iter()
                    .any(|p| p.target.device.key == r.target.device.key)
        })
    {
        return Err(Error::other("Arquivo de perfis de GPU inválido."));
    }
    Ok(())
}
fn login_queue(rows: &[Saved]) -> std::collections::VecDeque<Saved> {
    rows.iter()
        .filter(|r| r.startup && !r.suspended)
        .cloned()
        .collect()
}
fn read() -> Result<Vec<Saved>> {
    let rows = crate::library::load_optional::<Vec<Saved>>(FILE, 128 * 1024)?.unwrap_or_default();
    validate(&rows)?;
    Ok(rows)
}
fn register(enabled: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    let path = exe.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let command = format!(r#""{path}" --gpu-profiles"#);
    if enabled
        && (command.encode_utf16().count() > 260 || !exe.is_file() || path.starts_with(r"\\"))
    {
        return Err(Error::other("Use uma pasta local com caminho mais curto."));
    }
    let data = serde_json::json!({"enabled":enabled,"command":command}).to_string();
    crate::shell::with_input(include_str!("gpu_login.ps1"), &data)?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Manager {
    rows: Vec<Saved>,
    loaded: bool,
    message: String,
    queue: std::collections::VecDeque<Saved>,
}
impl Manager {
    pub(super) fn load(&mut self, login: bool) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match read() {
            Ok(rows) => {
                if login {
                    self.queue = login_queue(&rows);
                }
                self.rows = rows;
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    fn commit(&mut self, rows: Vec<Saved>, sync: bool) -> Result<()> {
        validate(&rows)?;
        if read()? != self.rows {
            self.rows = read()?;
            return Err(Error::other(
                "Perfis alterados. Confira a lista e tente novamente.",
            ));
        }
        crate::library::save(FILE, &rows)?;
        if sync && let Err(e) = register(rows.iter().any(|r| r.startup)) {
            crate::library::save(FILE, &self.rows)?;
            return Err(e);
        }
        self.rows = rows;
        Ok(())
    }
    fn save(&mut self, profile: Saved) -> Result<()> {
        let mut rows = self.rows.clone();
        rows.retain(|r| r.target.device.key != profile.target.device.key);
        rows.push(profile);
        self.commit(rows, false)
    }
    fn suspend(&mut self, target: &Replay, value: bool) -> Result<()> {
        let mut rows = self.rows.clone();
        let row = rows
            .iter_mut()
            .find(|r| &r.target == target)
            .ok_or_else(changed)?;
        if row.suspended == value {
            return Ok(());
        }
        row.suspended = value;
        self.commit(rows, false)
    }
    pub(super) fn status(&mut self, job: &Job, failed: bool) {
        if let Some(target) = job.replay.as_ref().or(job.saved.as_ref())
            && let Err(e) = self.suspend(target, failed)
        {
            self.message = e.to_string();
        }
    }
    pub(super) fn launch_next(&mut self) -> Result<Option<Job>> {
        let Some(row) = self.queue.pop_front() else {
            return Ok(None);
        };
        // Persist the interruption marker BEFORE asking for elevation.
        self.suspend(&row.target, true)?;
        let p = row.target;
        let label = row.name;
        Job::launch(
            label,
            p.device.key.clone(),
            p.mode(),
            p.bytes,
            p.levels.clone(),
            Some(p.device.clone()),
            Some(p),
        )
        .map(Some)
    }
    pub(super) fn waiting(&self) -> bool {
        !self.queue.is_empty()
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui, jobs: &mut [Job]) {
        self.load(false);
        ui.strong(tr!("Perfis por GPU", "GPU profiles", "Perfiles por GPU"));
        ui.weak(tr!("Salve durante uma sessão confirmada. Ao entrar no Windows, autorize a revalidação por GPU. Mantenha o aplicativo aberto.","Save during a verified session. At sign-in, approve validation for each GPU. Keep the app open.","Guarda durante una sesión confirmada. Al iniciar sesión autoriza la validación por GPU. Mantén la aplicación abierta."));
        for job in jobs.iter_mut() {
            if job.replay.is_some()
                || !matches!(job.mode, Mode::Combined | Mode::Efficiency)
                || !job.signals.sent(ACTIVE)
                || job.signals.sent(STOP)
            {
                continue;
            }
            let Some(device) = job.device.clone() else {
                ui.label("GPU • identificação indisponível para salvar");
                continue;
            };
            let Some(i) = (1..=STEPS).find(|i| job.signals.sent(efficiency::CHOSEN + i)) else {
                continue;
            };
            if ui
                .button(tr!(
                    "Salvar melhor perfil",
                    "Save best profile",
                    "Guardar mejor perfil"
                ))
                .clicked()
            {
                let enabled = self
                    .rows
                    .iter()
                    .any(|r| r.target.device.key == device.key && r.startup);
                let result = Replay::chosen(device, job.mode, job.bytes, &job.levels, i).and_then(
                    |target| {
                        self.save(Saved {
                            name: job.label.clone(),
                            target: target.clone(),
                            startup: enabled,
                            suspended: false,
                        })?;
                        job.saved = Some(target);
                        Ok(())
                    },
                );
                self.message = match result {
                    Ok(()) => tr!("Perfil salvo.", "Profile saved.", "Perfil guardado."),
                    Err(e) => e.to_string(),
                };
            }
        }
        let mut change = None;
        let can_apply = jobs.is_empty() && !self.waiting();
        for (i, row) in self.rows.iter().enumerate() {
            ui.label(format!("{} • {}", row.name, row.target.summary()));
            if row.suspended && !jobs.iter().any(|j| j.replay.as_ref() == Some(&row.target)) {
                ui.colored_label(
                    super::super::IRIS,
                    tr!(
                        "Reaplicação suspensa. Valide novamente.",
                        "Reapplication paused. Validate again.",
                        "Reaplicación suspendida. Valida de nuevo."
                    ),
                );
            }
            ui.horizontal_wrapped(|ui| {
                let mut enabled = row.startup;
                if ui
                    .checkbox(
                        &mut enabled,
                        tr!(
                            "Reaplicar ao entrar no Windows",
                            "Reapply at Windows sign-in",
                            "Reaplicar al iniciar Windows"
                        ),
                    )
                    .changed()
                {
                    change = Some((i, Some(enabled)));
                }
                if ui
                    .add_enabled(
                        can_apply,
                        egui::Button::new(tr!(
                            "Revalidar e aplicar",
                            "Validate and apply",
                            "Validar y aplicar"
                        )),
                    )
                    .clicked()
                {
                    self.queue.push_back(row.clone());
                }
                if ui
                    .add_enabled(
                        can_apply,
                        egui::Button::new(tr!(
                            "Excluir perfil",
                            "Delete profile",
                            "Eliminar perfil"
                        )),
                    )
                    .clicked()
                {
                    change = Some((i, None));
                }
            });
        }
        if let Some((i, on)) = change {
            let mut rows = self.rows.clone();
            if let Some(v) = on {
                rows[i].startup = v;
            } else {
                rows.remove(i);
            }
            match self.commit(rows, true) {
                Ok(()) => {
                    self.message.clear();
                    self.queue.retain(|q| self.rows.contains(q));
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }
}

#[cfg(test)]
pub(super) fn roundtrip(device: Device, plan: &[u32], stage: usize) -> Result<Replay> {
    let saved = Saved {
        name: "GeForce".into(),
        target: Replay::chosen(device, Mode::Combined, false, plan, stage)?,
        startup: true,
        suspended: false,
    };
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join(FILE);
    std::fs::write(&file, serde_json::to_vec(&[&saved])?)?;
    let mut rows: Vec<Saved> = serde_json::from_slice(&std::fs::read(file)?)?;
    validate(&rows)?;
    assert_eq!(rows[0], saved);
    Ok(rows.remove(0).target)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gpu(prefix: &str) -> Device {
        Device {
            key: format!("{prefix}{}", "1".repeat(64)),
            driver: 42,
        }
    }
    fn row(prefix: &str) -> Saved {
        Saved {
            name: "GPU".into(),
            target: Replay::chosen(
                gpu(prefix),
                Mode::Combined,
                false,
                &[100, 95, 90, 85, 80],
                2,
            )
            .unwrap(),
            startup: false,
            suspended: false,
        }
    }
    #[test]
    fn saved_stage_is_an_exact_ceiling() {
        let p = row("GPU-").target;
        assert_eq!(
            p.check(&gpu("GPU-"), Mode::Combined, false, &[100, 95, 90, 85, 80])
                .unwrap(),
            2
        );
        let mut changed = gpu("GPU-");
        changed.driver += 1;
        assert!(
            p.check(&changed, Mode::Combined, false, &[100, 95, 90])
                .is_err()
        );
        assert!(
            p.check(&gpu("IGCL-"), Mode::Combined, false, &[100, 95, 90])
                .is_err()
        );
        assert!(
            p.check(&gpu("GPU-"), Mode::Efficiency, false, &[100, 95, 90])
                .is_err()
        );
        assert!(
            p.check(&gpu("GPU-"), Mode::Combined, true, &[100, 95, 90])
                .is_err()
        );
        assert!(
            p.check(&gpu("GPU-"), Mode::Combined, false, &[100, 95, 89])
                .is_err()
        );
        assert!(
            p.check(&gpu("GPU-"), Mode::Combined, false, &[100, 95])
                .is_err()
        );
    }
    #[test]
    fn disallow_unknown_duplicate_and_unverified_profiles() {
        let saved = row("GPU-");
        assert!(validate(&[saved.clone(), saved.clone()]).is_err());
        let mut json = serde_json::to_value(&saved).unwrap();
        json["target"]["offset"] = serde_json::json!(500);
        assert!(serde_json::from_value::<Saved>(json).is_err());
        for levels in [
            vec![],
            vec![100],
            vec![100, 79],
            vec![100, 101],
            vec![100, 99, 98, 97, 96, 95],
            vec![u32::MAX, 1],
        ] {
            let mut x = saved.clone();
            x.target.levels = levels;
            assert!(validate(&[x]).is_err());
        }
        assert!(Replay::chosen(gpu("ADLX-"), Mode::Fan, false, &[100, 95], 1).is_err());
        assert!(Replay::chosen(gpu("IGCL-"), Mode::Efficiency, false, &[100, 95], 0).is_err());
        assert!(Replay::chosen(gpu("GPU-"), Mode::Combined, false, &[100, 95], 2).is_err());
    }
    #[test]
    fn login_is_per_device_and_skips_interrupted_validation() {
        let mut rows = [row("GPU-"), row("ADLX-"), row("IGCL-")];
        validate(&rows).unwrap();
        assert!(login_queue(&rows).is_empty());
        rows[0].startup = true;
        rows[1].startup = true;
        rows[1].suspended = true;
        assert_eq!(login_queue(&rows).len(), 1);
        rows[1].suspended = false;
        assert_eq!(login_queue(&rows).len(), 2);
        let eff = Replay::chosen(gpu("ADLX-"), Mode::Efficiency, false, &[100, 95], 1).unwrap();
        assert_eq!(eff.mode(), Mode::Efficiency);
        assert!(eff.summary().contains("95%"));
    }
    #[test]
    fn login_command_uses_literal_data_and_only_its_own_entry() {
        // Replace all registry access with a memory-only store.
        let script = include_str!("gpu_login.ps1")
            .replace("Get-ItemProperty ", "Read-TestEntry ")
            .replace("New-ItemProperty ", "Write-TestEntry ")
            .replace("Remove-ItemProperty ", "Clear-TestEntry ")
            .replace("Test-Path ", "Test-MemoryPath ")
            .replace("New-Item ", "New-MemoryPath ");
        let harness = r#"
function Test-MemoryPath($LiteralPath) {return $true}
function New-MemoryPath {throw 'unexpected path'}
function Read-TestEntry($LiteralPath) {return @{ 'TR Tweaks GPU'=$script:entry }}
function Write-TestEntry($LiteralPath,$Name,$PropertyType,$Value,[switch]$Force) {if($Name -ne 'TR Tweaks GPU'){throw 'name'};$script:entry=$Value}
function Clear-TestEntry($LiteralPath,$Name) {if($Name -ne 'TR Tweaks GPU'){throw 'name'};$script:entry=$null}
function Invoke-TestToggle {
"#;
        let test = format!(
            "{harness}\n{script}\n}}\n{}",
            r#"
$expected=$env:TRTWEAKS_INPUT
$env:TRTWEAKS_INPUT=ConvertTo-Json -InputObject @{enabled=$true;command=$expected} -Compress
Invoke-TestToggle
if ($script:entry -ne $expected){throw 'not set'}
$env:TRTWEAKS_INPUT=ConvertTo-Json -InputObject @{enabled=$false;command=$expected} -Compress
Invoke-TestToggle
if ($script:entry){throw 'not removed'}
$script:entry='external'
try { Invoke-TestToggle } catch { [Console]::Write($script:entry) }
"#
        );
        let result =
            crate::shell::with_input(&test, r#""C:\A B\TRTweaks.exe" --gpu-profiles"#).unwrap();
        assert_eq!(result, "external");
    }
}
