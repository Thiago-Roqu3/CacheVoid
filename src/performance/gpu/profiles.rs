//! The UI owns preferences. The elevated worker receives only a bounded
//! stage and identity, never a path or an arbitrary clock, and measures again.
use super::*;
use serde::{Deserialize, Serialize};
const FILE: &str = "gpu-profiles.json";
const MAX: usize = 16;
const REPORT: &str = "gpu-login.json";
// Keep the skip window even when sign-in occurs long after boot.
fn login_delay(uptime: Duration) -> Duration {
    Duration::from_secs(90)
        .saturating_sub(uptime)
        .max(Duration::from_secs(15))
}
fn uptime_ms() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::performance::gpu) struct Device {
    pub key: String,
    #[serde(with = "driver_version")]
    driver: u64,
}
// A packed Windows version can exceed the exact range of a JSON double.
// Write decimal text. Read legacy integers exactly, never approximate a match.
mod driver_version {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(value)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Version {
            Legacy(u64),
            Text(String),
        }
        match Version::deserialize(d)? {
            Version::Legacy(n) => Ok(n),
            Version::Text(v) if v.len() <= 20 && v.bytes().all(|c| c.is_ascii_digit()) => {
                v.parse().map_err(serde::de::Error::custom)
            }
            _ => Err(serde::de::Error::custom("versão de driver inválida")),
        }
    }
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
    pub(super) fn missing_adapter(&self) -> Error {
        if self.replay.is_some() {
            Error::other(tr!(
                "O perfil não corresponde à GPU ou à versão do driver. Faça uma nova varredura e salve o resultado.",
                "The GPU or driver does not match the profile. Scan again and save the result.",
                "La GPU o el controlador no coincide con el perfil. Repite la prueba y guarda el resultado."
            ))
        } else {
            Error::other(tr!(
                "GPU indisponível. Consulte as placas novamente.",
                "GPU unavailable. Refresh the device list.",
                "GPU no disponible. Actualiza la lista."
            ))
        }
    }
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
impl Saved {
    fn startup_enabled(&self) -> bool {
        self.startup && self.target.mode().enabled()
    }
}
fn login_queue(rows: &[Saved]) -> std::collections::VecDeque<Saved> {
    rows.iter()
        .filter(|r| r.startup_enabled() && !r.suspended)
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

// Only the normal UI writes this bounded diagnostic. Do not treat its
// contents as authorization or input to a later tuning session.
#[derive(Serialize)]
struct Event {
    unix_seconds: u64,
    uptime_ms: u64,
    pid: u32,
    version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_sha256: Option<String>,
    state: &'static str,
    profile: Option<String>,
    device: Option<String>,
    nvml: Option<Reading>,
}
#[derive(Serialize)]
struct Reading {
    driver: String,
    core_offset_mhz: i32,
    vram_offset_mhz: i32,
    requested_mw: u32,
    enforced_mw: u32,
    temperature_c: u32,
    fans_auto_and_target: Vec<(bool, u32)>,
}
fn readback(device: &Device) -> Result<Reading> {
    let driver = Driver::open()?;
    // Diagnostics may read a new driver for the same GPU. Tuning still
    // requires an exact version match in both the worker and the scan.
    let (card, actual) = driver
        .cards()?
        .into_iter()
        .find_map(|card| {
            let actual = Device::read(&card.board).ok()?;
            (actual.key == device.key).then_some((card, actual))
        })
        .ok_or(io::ErrorKind::NotFound)?;
    let n = card.count()?;
    if n > 8 {
        return Err(changed());
    }
    Ok(Reading {
        driver: actual.driver.to_string(),
        core_offset_mhz: card.clock()?.value,
        vram_offset_mhz: card.offset(true)?.value,
        requested_mw: card.requested()?,
        enforced_mw: card.enforced()?,
        temperature_c: card.temperature()?,
        fans_auto_and_target: (0..n).map(|i| card.state(i)).collect::<Result<_>>()?,
    })
}
impl Event {
    fn new(state: &'static str, p: Option<&Replay>) -> Self {
        let nvml = p
            .filter(|s| s.device.key.starts_with("GPU-"))
            .and_then(|s| readback(&s.device).ok());
        Self {
            unix_seconds: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            uptime_ms: uptime_ms(),
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION"),
            // Local diagnostic only. Several release candidates can share a version.
            image_sha256: if state == "queued" {
                std::env::current_exe()
                    .and_then(std::fs::read)
                    .ok()
                    .map(|image| crate::sha256_hex(&image))
            } else {
                None
            },
            state,
            profile: p.map(Replay::summary),
            device: p.map(|s| s.device.key.chars().take(16).collect()),
            nvml,
        }
    }
}
#[derive(Default)]
pub(super) struct Manager {
    rows: Vec<Saved>,
    loaded: bool,
    message: String,
    queue: std::collections::VecDeque<Saved>,
    login_after: Option<Instant>,
    login_lock: Option<OwnedHandle>,
    events: Vec<Event>,
}
impl Manager {
    pub(super) fn record(&mut self, state: &'static str, target: Option<&Replay>) {
        self.events.push(Event::new(state, target));
        if let Err(e) = crate::library::save(REPORT, &self.events) {
            self.message = format!("GPU • falha no registro de inicialização • {e}");
        }
    }
    pub(super) fn load(&mut self, login: bool) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match read() {
            Ok(rows) => {
                if login {
                    // Tests simulate two instances in one process. Keep them
                    // independent from the user's running sign-in session.
                    #[cfg(test)]
                    let lock = named_lock(&format!(
                        r"Local\TRTweaks-GPU-Login-Test-{}",
                        std::process::id()
                    ));
                    #[cfg(not(test))]
                    let lock = named_lock(r"Local\TRTweaks-GPU-Login");
                    match lock {
                        Ok(lock) => {
                            self.login_lock = Some(lock);
                            self.queue = login_queue(&rows);
                            if !self.queue.is_empty() {
                                self.login_after = Some(
                                    Instant::now()
                                        + login_delay(Duration::from_millis(uptime_ms())),
                                );
                                self.record("queued", None);
                            } else {
                                self.message = tr!(
                                    "Nenhum perfil habilitado para iniciar.",
                                    "No profiles enabled at sign-in.",
                                    "No hay perfiles activos para iniciar."
                                );
                            }
                        }
                        Err(e) => self.message = format!("GPU • inicialização indisponível • {e}"),
                    }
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
        if sync && let Err(e) = register(rows.iter().any(Saved::startup_enabled)) {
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
    pub(super) fn status(&mut self, job: &Job, worker_failed: bool) {
        let failed = worker_failed || !job.signals.sent(ACTIVE);
        if job.login {
            let state = if worker_failed {
                "worker_failed"
            } else if !failed {
                if job.task.is_some() {
                    "active"
                } else {
                    "restored"
                }
            } else if job.signals.sent(STOP) {
                "stopped_before_activation"
            } else {
                job.signals
                    .rejection()
                    .map_or("unconfirmed", |(reason, _)| reason)
            };
            self.record(state, job.replay.as_ref());
        }
        if let Some(target) = job.replay.as_ref().or(job.saved.as_ref())
            && let Err(e) = self.suspend(target, failed)
        {
            self.message = e.to_string();
        }
    }
    pub(super) fn launch_next(&mut self) -> Result<Option<Job>> {
        let login = self.login_after.is_some();
        if self.login_after.is_some_and(|time| Instant::now() < time) {
            return Ok(None);
        }
        let Some(row) = self.queue.pop_front() else {
            return Ok(None);
        };
        if self.queue.is_empty() {
            self.login_after = None;
        }
        if !row.target.mode().enabled() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        // Persist the interruption marker BEFORE asking for elevation.
        self.suspend(&row.target, true)?;
        if let Err(e) = efficiency::check_controller() {
            if login {
                self.record("controller_conflict", Some(&row.target));
            }
            return Err(e);
        }
        if login {
            self.record("requested", Some(&row.target));
            if self
                .events
                .last()
                .and_then(|event| event.nvml.as_ref())
                .is_some_and(|n| n.driver != row.target.device.driver.to_string())
            {
                self.record("driver_mismatch", Some(&row.target));
                return Err(Error::other(tr!(
                    "Versão do driver diferente da salva. Execute uma nova varredura.",
                    "Saved driver version differs. Scan again.",
                    "El controlador no coincide. Repite la prueba."
                )));
            }
        }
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
        .map(|mut job| {
            job.login = login;
            Some(job)
        })
    }
    pub(super) fn waiting(&self) -> bool {
        !self.queue.is_empty()
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui, jobs: &mut [Job]) {
        let colors = crate::ui::palette(ui);
        self.load(false);
        ui.strong(tr!("Perfis por GPU", "GPU profiles", "Perfiles por GPU"));
        ui.weak(tr!("Salve durante uma sessão confirmada. Ao entrar no Windows, autorize a revalidação por GPU. Mantenha o aplicativo aberto.","Save during a verified session. At sign-in, approve validation for each GPU. Keep the app open.","Guarda durante una sesión confirmada. Al iniciar sesión autoriza la validación por GPU. Mantén la aplicación abierta."));
        if let Some(time) = self.login_after {
            let seconds = time.saturating_duration_since(Instant::now()).as_secs() + 1;
            if time > Instant::now() {
                ui.label(tr!(
                    "Aguardando o início do Windows • {seconds} s",
                    "Waiting for Windows startup • {seconds} s",
                    "Esperando el inicio de Windows • {seconds} s"
                ));
            }
            if ui
                .button(tr!(
                    "Pular nesta entrada",
                    "Skip this sign-in",
                    "Omitir este inicio"
                ))
                .clicked()
            {
                self.queue.clear();
                self.login_after = None;
                self.record("skipped", None);
            }
        }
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
                    .any(|r| r.target.device.key == device.key && r.startup_enabled());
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
            let supported = row.target.mode().enabled();
            if !supported {
                ui.weak(tr!(
                    "Perfil combinado preservado. Overclock desativado nesta versão.",
                    "Combined profile retained. Overclocking is disabled in this version.",
                    "Perfil combinado conservado. Overclock desactivado en esta versión."
                ));
            } else if row.suspended && !jobs.iter().any(|j| j.replay.as_ref() == Some(&row.target))
            {
                ui.colored_label(
                    colors.violet,
                    tr!(
                        "Reaplicação suspensa. Valide novamente.",
                        "Reapplication paused. Validate again.",
                        "Reaplicación suspendida. Valida de nuevo."
                    ),
                );
            }
            ui.horizontal_wrapped(|ui| {
                let mut enabled = row.startup;
                if (supported || enabled)
                    && ui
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
                if supported
                    && ui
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
                    if self.queue.is_empty() {
                        self.login_after = None;
                    }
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
pub(super) fn print_verified_profile(board: &Board, target: &Replay) -> Result<()> {
    if std::env::var_os("TR_TEST_SHOW_CONFIRMED_PROFILE").is_some() {
        let rows = [Saved {
            name: board.label(),
            target: target.clone(),
            startup: false,
            suspended: false,
        }];
        validate(&rows)?;
        println!("confirmed={}", serde_json::to_string(&rows)?);
    }
    Ok(())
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
    #[ignore = "Read-only check of a single queued NVIDIA combined profile against live hardware."]
    fn hardware_login_preflight() -> Result<()> {
        let path = std::env::var_os("TR_TEST_PROFILE_FILE").ok_or_else(changed)?;
        let rows: Vec<Saved> = serde_json::from_slice(&std::fs::read(path)?)?;
        validate(&rows)?;
        assert_eq!(rows.len(), 1);
        let target = &rows[0].target;
        assert!(target.combined && login_queue(&rows).is_empty());
        efficiency::check_controller()?;
        let driver = Driver::open()?;
        let card = driver
            .cards()?
            .into_iter()
            .find(|c| Device::read(&c.board).ok().as_ref() == Some(&target.device))
            .ok_or_else(changed)?;
        let plan = combined::Setup {
            card: &card,
            core: &Nvidia(&card, false),
            memory: &Nvidia(&card, true),
            fans: &card,
        }
        .plan()?;
        let stage = target.check(&Device::read(&card.board)?, Mode::Combined, false, &plan)?;
        println!(
            "{} stage={stage} limit={} mW",
            card.board.label(),
            plan[stage]
        );
        Ok(())
    }

    #[test]
    fn driver_versions_above_double_precision_are_exact() {
        let mut saved = row("GPU-");
        let version = (32u64 << 48) + (16 << 16) + 2147;
        saved.target.device.driver = version;
        let json = serde_json::to_string(&saved).unwrap();
        let token = format!("\"{version}\"");
        assert!(json.contains(&token));
        assert_eq!(serde_json::from_str::<Saved>(&json).unwrap(), saved);
        let legacy = json.replace(&token, &version.to_string());
        assert_eq!(serde_json::from_str::<Saved>(&legacy).unwrap(), saved);
        let rounded =
            serde_json::from_str::<Saved>(&json.replace(&token, &(version + 1).to_string()))
                .unwrap();
        assert!(
            rounded
                .target
                .check(&saved.target.device, Mode::Combined, false, &[100, 95, 90])
                .is_err()
        );
        for value in ["1.5", "-1", "null", "\"1e4\"", "\"18446744073709551616\""] {
            assert!(serde_json::from_str::<Saved>(&json.replace(&token, value)).is_err());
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
    fn old_combined_profiles_are_preserved_but_cannot_launch() -> Result<()> {
        let mut rows = [row("GPU-"), row("ADLX-"), row("IGCL-")];
        for r in &mut rows {
            r.startup = true;
        }
        crate::library::save(FILE, &rows)?;
        assert!(login_queue(&read()?).is_empty());
        assert!(!rows.iter().any(Saved::startup_enabled));
        let mut manager = Manager::default();
        manager.load(false);
        for r in &rows {
            manager.queue.push_back(r.clone());
            assert!(matches!(manager.launch_next(),Err(e) if e.kind()==io::ErrorKind::Unsupported));
        }
        assert_eq!(read()?, rows);
        Ok(())
    }
    #[test]
    fn login_is_per_device_and_skips_interrupted_validation() {
        let mut rows = [row("GPU-"), row("ADLX-"), row("IGCL-")];
        rows[0].target.combined = false;
        rows[1].target.combined = false;
        rows[2].startup = true;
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
    fn sign_in_avoids_early_boot_and_keeps_the_skip_window() {
        for (uptime, expected) in [(0, 90), (27, 63), (75, 15), (90, 15), (3600, 15)] {
            assert_eq!(
                login_delay(Duration::from_secs(uptime)),
                Duration::from_secs(expected)
            );
        }
    }
    #[test]
    fn login_waits_once_and_a_second_instance_cannot_launch_the_same_queue() -> Result<()> {
        let mut saved = row("IGCL-");
        saved.target.combined = false;
        saved.startup = true;
        crate::library::save(FILE, &[&saved])?;
        let mut login = Manager::default();
        login.load(true);
        assert!(login.waiting());
        assert!(login.launch_next()?.is_none());
        assert_eq!(read()?, [saved.clone()]);
        let mut other = Manager::default();
        other.load(true);
        assert!(!other.waiting());
        let events = crate::library::load::<Vec<serde_json::Value>>(REPORT)?;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["state"], "queued");
        assert_eq!(
            events[0]["image_sha256"],
            crate::sha256_hex(&std::fs::read(std::env::current_exe()?)?)
        );
        assert!(events[0]["nvml"].is_null());
        login.suspend(&saved.target, true)?;
        assert!(login_queue(&read()?).is_empty());
        login.suspend(&saved.target, false)?;
        assert_eq!(login_queue(&read()?).len(), 1);
        Ok(())
    }
    #[test]
    fn an_ordinary_launch_never_queues_a_profile() -> Result<()> {
        let mut saved = row("ADLX-");
        saved.target.combined = false;
        saved.startup = true;
        crate::library::save(FILE, &[saved])?;
        let mut manual = Manager::default();
        manual.load(false);
        assert!(!manual.waiting());
        assert!(manual.events.is_empty());
        assert!(!crate::library::data(REPORT)?.exists());
        Ok(())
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
