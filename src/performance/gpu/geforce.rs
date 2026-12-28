//! Session-only graphics tuning. Only the UAC worker may change clocks.
//! It owns the rollback guard and watches the UI process even off the GPU tab.
#[path = "profiles.rs"]
pub(crate) mod profiles;
use profiles::{Device, Replay};
#[path = "fans.rs"]
mod cooling;
#[path = "efficiency.rs"]
pub(super) mod efficiency;
pub(super) use efficiency::combined;
#[path = "intel.rs"]
mod intel;
use super::amd::Mode;
pub(super) use cooling::Fans;
use cooling::{fan_cap, fans};

fn setting(mode: Mode, stage: i32, intel: bool, bytes: bool) -> String {
    let steps = stage / STEP;
    match mode {
        Mode::Combined => super::mode_name(mode),
        Mode::Efficiency => format!("{} • {:.1} W", super::mode_name(mode), stage as f64 / 1000.),
        Mode::Memory if intel && bytes => format!("VRAM +{:.2} GB/s", steps as f64 * 0.05),
        Mode::Memory if intel => format!("VRAM +{} MT/s", steps * 50),
        Mode::Memory => format!("VRAM • offset NVML +{} MHz", memory_target(stage)),
        Mode::Undervolt => format!("Undervolt −{} mV", steps * 5),
        Mode::Fan => tr!(
            "Ventoinha • 75–100%",
            "Fan • 75–100%",
            "Ventilador • 75–100%"
        ),
        _ => format!("GPU +{stage} MHz"),
    }
}
fn parse_request(text: &str) -> Result<(Mode, &str)> {
    let (op, id) = text.split_once(':').ok_or(io::ErrorKind::InvalidInput)?;
    let mode = match op {
        "0" => Mode::Core,
        "1" => Mode::Memory,
        "2" => Mode::Undervolt,
        "3" => Mode::Fan,
        "5" => Mode::Efficiency,
        "6" => Mode::Combined,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    if !["GPU-", "IGCL-", "ADLX-"]
        .iter()
        .any(|prefix| id.starts_with(prefix))
        || (id.starts_with("GPU-") && mode == Mode::Undervolt)
    {
        return Err(io::ErrorKind::Unsupported.into());
    }
    if !mode.enabled() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok((mode, id))
}

use super::nvml::{Board, Card, Clock, Driver, Load};
use crate::{admin, egui, localized as tr};
use std::{
    io::{self, Error, Result},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_TIMEOUT},
    System::Threading::*,
};

const STEP: i32 = 15;
const STEPS: usize = 4;
const MAX: i32 = STEP * STEPS as i32;
const ACTIVE: usize = STEPS + 2;
const STOP: usize = 0;
const BASE: usize = 1;

fn limit(clock: Clock) -> Result<i32> {
    if clock.value != 0 || clock.min > 0 || clock.max < STEP {
        return Err(Error::other(tr!(
            "Offset externo ou faixa incompatível. Restaure o perfil original.",
            "External offset or unsupported range. Restore the original profile.",
            "Offset externo o rango incompatible. Restaura el perfil original."
        )));
    }
    Ok(clock.max.min(MAX) / STEP * STEP)
}
fn thermal(t: u32) -> Result<()> {
    if !(1..78).contains(&t) {
        return Err(Error::other(format!("GPU • {t} °C • STOP")));
    }
    Ok(())
}

// Named events only convey cancellation and progress. No UI-provided clock
// or device pointer crosses the privilege boundary.
struct Signals(Vec<OwnedHandle>);
fn owned(raw: *mut std::ffi::c_void) -> Result<OwnedHandle> {
    if raw.is_null() {
        Err(Error::last_os_error())
    } else {
        Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
    }
}
impl Signals {
    fn connect(key: u64, create: bool) -> Result<Self> {
        let mut list = Vec::new();
        for i in 0..=efficiency::LOW_EFFICIENCY {
            let name: Vec<u16> = format!("Local\\TRTweaks-OC-{key:016x}-{i}\0")
                .encode_utf16()
                .collect();
            let handle = unsafe {
                if create {
                    let event = owned(CreateEventW(std::ptr::null(), 1, 0, name.as_ptr()))?;
                    if GetLastError() == ERROR_ALREADY_EXISTS {
                        return Err(io::ErrorKind::AlreadyExists.into());
                    }
                    event
                } else {
                    let access = if i == STOP {
                        SYNCHRONIZATION_SYNCHRONIZE
                    } else {
                        EVENT_MODIFY_STATE
                    };
                    owned(OpenEventW(access, 0, name.as_ptr()))?
                }
            };
            list.push(handle);
        }
        Ok(Self(list))
    }
    fn send(&self, index: usize) -> Result<()> {
        if unsafe { SetEvent(self.0[index].as_raw_handle()) } == 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }
    fn rejection(&self) -> Option<(&'static str, String)> {
        if self.sent(efficiency::LOW_RATE) {
            Some((
                "low_performance",
                tr!(
                    "Desempenho abaixo de 95% da referência.",
                    "Performance below 95% of baseline.",
                    "Rendimiento inferior al 95% de la referencia."
                ),
            ))
        } else if self.sent(efficiency::HIGH_DRAW) {
            Some((
                "insufficient_savings",
                tr!(
                    "O consumo caiu menos de 2% ou aumentou.",
                    "Power consumption fell by less than 2% or increased.",
                    "El consumo bajó menos del 2% o aumentó."
                ),
            ))
        } else if self.sent(efficiency::LOW_EFFICIENCY) {
            Some((
                "insufficient_efficiency",
                tr!(
                    "Ganho de eficiência abaixo de 2%.",
                    "Efficiency gain below 2%.",
                    "Mejora de eficiencia inferior al 2%."
                ),
            ))
        } else {
            None
        }
    }
    fn sent(&self, index: usize) -> bool {
        unsafe { WaitForSingleObject(self.0[index].as_raw_handle(), 0) != WAIT_TIMEOUT }
    }
}

pub(super) trait Control {
    fn read(&self) -> Result<Clock>;
    fn set(&self, mhz: i32) -> Result<()>;
}
// The 4060 driver rounds odd memory offsets down to even values.
// Use explicit reversible targets. Never accept an arbitrary rounded
// readback: a different value could belong to another controller.
fn memory_target(stage: i32) -> i32 {
    stage & !1
}
fn memory_stage(mut c: Clock) -> Result<Clock> {
    let stages = 0..=STEPS as i32;
    c.value = stages
        .clone()
        .map(|i| i * STEP)
        .find(|&s| memory_target(s) == c.value)
        .ok_or_else(changed)?;
    c.max = stages
        .map(|i| i * STEP)
        .rev()
        .find(|&s| memory_target(s) <= c.max)
        .ok_or_else(changed)?;
    Ok(c)
}
struct Nvidia<'a>(&'a Card<'a>, bool);
impl Control for Nvidia<'_> {
    fn read(&self) -> Result<Clock> {
        let c = self.0.offset(self.1)?;
        if self.1 { memory_stage(c) } else { Ok(c) }
    }
    fn set(&self, mhz: i32) -> Result<()> {
        self.0
            .write(self.1, if self.1 { memory_target(mhz) } else { mhz })
    }
}
struct Session<'a> {
    gpu: &'a dyn Control,
    current: i32,
    previous: i32,
}
fn changed() -> Error {
    Error::other(tr!(
        "Offset alterado. Confira o driver.",
        "Offset changed. Check driver settings.",
        "Offset cambiado. Comprueba el controlador."
    ))
}
impl Session<'_> {
    fn verify(&self) -> Result<Clock> {
        let c = self.gpu.read()?;
        if c.value != self.current {
            return Err(changed());
        }
        Ok(c)
    }
    fn advance(&mut self) -> Result<()> {
        self.move_to(self.current + STEP)
    }
    fn move_to(&mut self, next: i32) -> Result<()> {
        let c = self.verify()?;
        if next == self.current {
            return Ok(());
        }
        if next < STEP
            || next % STEP != 0
            || next > self.current + STEP
            || next > MAX
            || next > c.max
            || c.min > 0
        {
            return Err(changed());
        }
        // A failed setter can still have changed hardware. Remember both
        // possible states until a successful readback.
        self.previous = self.current;
        self.current = next;
        self.gpu.set(next)?;
        self.verify()?;
        self.previous = next;
        Ok(())
    }
    fn restore(&mut self) -> Result<()> {
        if self.current == 0 {
            return Ok(());
        }
        let value = self.gpu.read()?.value;
        if value != 0 {
            if value != self.current && value != self.previous {
                return Err(changed());
            }
            self.gpu.set(0)?;
            if self.gpu.read()?.value != 0 {
                return Err(changed());
            }
        }
        self.current = 0;
        Ok(())
    }
}
impl Drop for Session<'_> {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

pub(super) struct Worker {
    replay: Option<Replay>,
    scan_lock: std::cell::RefCell<Option<OwnedHandle>>,
    parent: OwnedHandle,
    signals: Signals,
}
impl Worker {
    pub(super) fn active(&self) -> Result<()> {
        // Replays on different adapters may coexist, but their benchmarks
        // must never overlap. The adapter lock lasts until rollback finishes.
        if self.replay.is_some() {
            self.scan_lock.borrow_mut().take();
        }
        self.signals.send(ACTIVE)
    }
    pub(super) fn stopped(&self, ms: u32) -> bool {
        let handles = [
            self.parent.as_raw_handle(),
            self.signals.0[STOP].as_raw_handle(),
        ];
        unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, ms) != WAIT_TIMEOUT }
    }
    fn scan(&self, card: &Card<'_>, memory: bool, s: &mut Session<'_>, cap: i32) -> Result<()> {
        if self.stopped(0) {
            return Ok(());
        }
        card.check_profile()?;
        let mut load = Some(Load::new(&card.board)?);
        self.sweep(
            s,
            cap,
            || {
                if memory && card.clock()?.value != 0 {
                    return Err(changed());
                }
                card.temperature()
            },
            || {
                if memory {
                    if card.clock()?.value != 0
                        || crate::cache::processes()?.contains("msiafterburner")
                    {
                        return Err(changed());
                    }
                } else {
                    card.check_profile()?;
                }
                card.loaded()
            },
            |running| {
                if running {
                    if memory {
                        load.as_mut()
                            .ok_or(io::ErrorKind::NotConnected)?
                            .memory_check()?
                    }
                    let start = Instant::now();
                    let gpu = load.as_mut().ok_or(io::ErrorKind::NotConnected)?;
                    while start.elapsed() < Duration::from_millis(250) {
                        gpu.batch()?
                    }
                } else {
                    load.take();
                }
                Ok(())
            },
        )
    }
    fn sweep(
        &self,
        s: &mut Session<'_>,
        cap: i32,
        temperature: impl Fn() -> Result<u32>,
        mut loaded: impl FnMut() -> Result<bool>,
        mut workload: impl FnMut(bool) -> Result<()>,
    ) -> Result<()> {
        loop {
            self.signals.send(BASE + (s.current / STEP) as usize)?;
            let mut consecutive = 0;
            let mut peak = 0;
            // Require 12 consecutive loaded observations at each step,
            // including a baseline before the first write.
            for _ in 0..24 {
                for _ in 0..4 {
                    if self.stopped(0) {
                        return Ok(());
                    }
                    let t = temperature()?;
                    thermal(t)?;
                    peak = peak.max(t);
                    s.verify()?;
                    workload(true)?;
                }
                consecutive = if loaded()? { consecutive + 1 } else { 0 };
                if consecutive >= 12 {
                    break;
                }
            }
            if consecutive < 12 {
                return Err(Error::other("GPU • carga insuficiente"));
            }
            if self.stopped(0) {
                return Ok(());
            }
            peak = peak.max(temperature()?);
            thermal(peak)?;
            s.verify()?;
            if s.current == cap || peak >= 72 {
                if s.current == 0 {
                    return Err(Error::other(format!("GPU • {peak} °C ≥ 72 °C")));
                }
                break;
            }
            if self.stopped(0) {
                return Ok(());
            }
            s.advance()?;
        }
        workload(false)?;
        self.signals.send(ACTIVE)?;
        while !self.stopped(500) {
            thermal(temperature()?)?;
            if crate::cache::processes()?.contains("msiafterburner") {
                return Err(changed());
            }
            s.verify()?;
        }
        Ok(())
    }
}

fn named_lock(name: &str) -> Result<OwnedHandle> {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let lock = owned(unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) })?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(lock)
}
pub(super) fn tuning_lock() -> Result<OwnedHandle> {
    named_lock(r"Global\TRTweaks-GeForce-Tuning")
}
pub(super) fn adapter_lock(id: &str) -> Result<OwnedHandle> {
    named_lock(&format!(
        r"Global\TRTweaks-GPU-{}",
        crate::sha256_hex(id.as_bytes())
    ))
}
pub(crate) fn run(uuid: String, pid: u32, key: u64, replay: Option<Replay>) -> Result<()> {
    let (mode, uuid) = parse_request(&uuid)?;
    if let Some(p) = &replay
        && (!p.valid() || p.device.key != uuid || p.mode() != mode)
    {
        return Err(changed());
    }
    let worker = Worker {
        parent: owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) })?,
        signals: Signals::connect(key, false)?,
        replay,
        scan_lock: std::cell::RefCell::new(Some(tuning_lock()?)),
    };
    if uuid.starts_with("ADLX-") {
        return super::amd::session(uuid, mode, &worker);
    }
    if uuid.starts_with("IGCL-") {
        let card = intel::Intel::cards()
            .find(|c| worker.matches(&c.board.uuid, uuid, || Device::read(&c.board).ok()))
            .ok_or_else(|| worker.missing_adapter())?;
        let _adapter = adapter_lock(&card.board.uuid)?;
        if mode == Mode::Combined {
            return card.combined(&worker);
        }
        if mode == Mode::Efficiency {
            return efficiency::run(&worker, &card);
        }
        return card.run(&worker, mode);
    }
    let driver = Driver::open()?;
    let card = driver
        .cards()?
        .into_iter()
        .find(|c| worker.matches(&c.board.uuid, uuid, || Device::read(&c.board).ok()))
        .ok_or_else(|| worker.missing_adapter())?;
    let _adapter = adapter_lock(&card.board.uuid)?;
    if mode == Mode::Combined {
        let core = Nvidia(&card, false);
        let memory = Nvidia(&card, true);
        let setup = combined::Setup {
            card: &card,
            core: &core,
            memory: &memory,
            fans: &card,
        };
        return setup.run(&worker);
    }
    if mode == Mode::Efficiency {
        return efficiency::run(&worker, &card);
    }
    card.check_profile()?;
    if mode == Mode::Fan {
        fan_cap(&card)?;
        admin::confirm(&format!(
            "{} • Ventoinhas de 75 a 100% por sessão. Risco de ruído e aquecimento em caso de falha. Feche outros controladores.",
            card.board.label()
        ))?;
        return fans(&worker, &card, || card.temperature());
    }
    let memory = mode == Mode::Memory;
    let control = Nvidia(&card, memory);
    let cap = nv_cap(&card, memory)?;
    let title = setting(mode, cap, false, false);
    admin::confirm(&format!(
        "{}\nOverclock até {title}. Teste sob carga e ajuste até sair do TR Tweaks. Pode causar travamentos e perda de dados. Salve seu trabalho e desative outros perfis.",
        card.board.label()
    ))?;
    if nv_cap(&card, memory)? != cap {
        return Err(changed());
    }
    let initial = card.temperature()?;
    thermal(initial)?;
    if initial >= 72 {
        return Err(Error::other(format!("GPU • {initial} °C ≥ 72 °C")));
    }
    let mut session = Session {
        gpu: &control,
        current: 0,
        previous: 0,
    };
    let outcome = worker.scan(&card, memory, &mut session, cap);
    finish(session, outcome)
}
fn finish(mut session: Session<'_>, outcome: Result<()>) -> Result<()> {
    let mut restored = session.restore();
    for _ in 0..2 {
        if restored.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
        restored = session.restore();
    }
    restored.map_err(|e|Error::other(format!("Não foi possível confirmar a restauração do ajuste. Confira a GPU antes de continuar. {e}")))?;
    outcome
}

fn nv_cap(card: &Card<'_>, memory: bool) -> Result<i32> {
    card.check_profile()?;
    if memory && card.clock()?.value != 0 {
        return Err(changed());
    }
    if !memory && card.offset(true).is_ok_and(|c| c.value != 0) {
        return Err(changed());
    }
    limit(Nvidia(card, memory).read()?)
}
struct Offer {
    levels: Vec<u32>,
    bytes: bool,
    board: Board,
    modes: Vec<(Mode, Result<i32>)>,
}
fn discover() -> Result<Vec<Offer>> {
    let mut list: Vec<_> = intel::Intel::cards()
        .map(|c| {
            let memory = c.cap(Mode::Memory);
            let power = efficiency::limits(&c);
            let combined = c.combined_cap();
            Offer {
                levels: power.as_ref().cloned().unwrap_or_default(),
                bytes: c.bytes(),
                board: c.board.clone(),
                modes: vec![
                    (Mode::Combined, combined),
                    (Mode::Efficiency, power.map(|v| v[0] as i32)),
                    (Mode::Core, c.cap(Mode::Core)),
                    (Mode::Memory, memory),
                    (Mode::Undervolt, c.cap(Mode::Undervolt)),
                    (Mode::Fan, c.cap(Mode::Fan)),
                ],
            }
        })
        .collect();
    match Driver::open() {
        Ok(driver) => {
            for card in driver.cards()? {
                let power = efficiency::limits(&card);
                let combined = combined::Setup {
                    card: &card,
                    core: &Nvidia(&card, false),
                    memory: &Nvidia(&card, true),
                    fans: &card,
                }
                .plan()
                .map(|v| (v.len() - 1) as i32 * STEP);
                list.push(Offer {
                    levels: power.as_ref().cloned().unwrap_or_default(),
                    bytes: false,
                    modes: vec![
                        (Mode::Combined, combined),
                        (Mode::Efficiency, power.map(|v| v[0] as i32)),
                        (Mode::Core, nv_cap(&card, false)),
                        (Mode::Memory, nv_cap(&card, true)),
                        (Mode::Fan, card.check_profile().and_then(|_| fan_cap(&card))),
                    ],
                    board: card.board,
                });
            }
        }
        Err(e) if list.is_empty() => return Err(e),
        _ => {}
    }
    Ok(list)
}
struct Job {
    login: bool,
    saved: Option<Replay>,
    replay: Option<Replay>,
    device: Option<Device>,
    acknowledged: bool,
    target_seen: bool,
    levels: Vec<u32>,
    bytes: bool,
    mode: Mode,
    intel: bool,
    label: String,
    signals: Signals,
    task: Option<JoinHandle<Result<String>>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.signals.send(STOP);
    }
}
impl Job {
    fn launch(
        label: String,
        uuid: String,
        mode: Mode,
        bytes: bool,
        levels: Vec<u32>,
        device: Option<Device>,
        replay: Option<Replay>,
    ) -> Result<Self> {
        if !mode.enabled() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let intel = uuid.starts_with("IGCL-");
        let uuid = format!("{}:{uuid}", mode as i32);
        let key = getrandom::u64().map_err(|_| Error::other("RNG"))?;
        let signals = Signals::connect(key, true)?;

        let saved = replay.clone();
        let task = std::thread::Builder::new().spawn(move || {
            admin::request(admin::Task::GeForce(uuid, std::process::id(), key, saved))
        })?;
        Ok(Self {
            device,
            replay,
            login: false,
            saved: None,
            acknowledged: false,
            target_seen: false,
            label,
            levels,
            bytes,
            mode,
            intel,
            signals,
            task: Some(task),
        })
    }
    fn show(&self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        ui.label(&self.label);
        let phase = (BASE..ACTIVE).rev().find(|&i| self.signals.sent(i));
        if self.signals.sent(STOP) {
            ui.label(tr!(
                "Parando e verificando o ajuste…",
                "Stopping and verifying settings…",
                "Deteniendo y verificando el ajuste…"
            ));
            return;
        }
        if matches!(self.mode, Mode::Efficiency | Mode::Combined) {
            let best = (1..=STEPS).find(|i| self.signals.sent(efficiency::CHOSEN + i));
            if let Some(index) = best.or_else(|| phase.map(|p| p - BASE))
                && index < self.levels.len()
            {
                let limit = if self.label.starts_with("AMD ADLX") {
                    format!("{}%", self.levels[index])
                } else {
                    format!("{:.1} W", self.levels[index] as f64 / 1000.)
                };
                let text = if self.signals.sent(ACTIVE) {
                    tr!("Limite ativo", "Active limit", "Límite activo")
                } else if best.is_some() {
                    tr!(
                        "Confirmando limite",
                        "Verifying limit",
                        "Verificando límite"
                    )
                } else {
                    tr!(
                        "Teste de eficiência",
                        "Efficiency test",
                        "Prueba de eficiencia"
                    )
                };
                ui.colored_label(colors.accent, format!("{text} • {limit}"));
                if self.mode == Mode::Combined {
                    if index == 0 {
                        ui.label(tr!(
                            "Referência de fábrica",
                            "Factory baseline",
                            "Referencia de fábrica"
                        ));
                    } else {
                        let stage = index as i32 * STEP;
                        let mem = if self.label.starts_with("AMD ADLX") {
                            format!("VRAM +{stage} MHz")
                        } else {
                            setting(Mode::Memory, stage, self.intel, self.bytes)
                        };
                        ui.label(format!("GPU +{stage} MHz • {mem}"));
                        ui.label(tr!(
                            "Controle de ventoinhas ativo",
                            "Fan control active",
                            "Control de ventiladores activo"
                        ));
                    }
                }
            } else {
                crate::ui::motion::busy(ui);
            }
        } else if self.label.starts_with("AMD ADLX") {
            ui.label(if self.signals.sent(ACTIVE) {
                "ADLX • ativo"
            } else {
                "ADLX • aguardando confirmação ou ajuste"
            });
        } else if self.mode == Mode::Fan && self.signals.sent(ACTIVE) {
            ui.colored_label(colors.accent, setting(self.mode, 0, self.intel, self.bytes));
        } else if let Some(stage) = phase {
            let mhz = setting(
                self.mode,
                (stage - BASE) as i32 * STEP,
                self.intel,
                self.bytes,
            );
            if self.signals.sent(ACTIVE) {
                ui.colored_label(
                    colors.accent,
                    tr!(
                        "Ativo nesta sessão • {mhz}",
                        "Active this session • {mhz}",
                        "Activo en esta sesión • {mhz}"
                    ),
                );
            } else {
                crate::ui::motion::busy(ui);
                ui.label(tr!(
                    "Teste em carga • {mhz}",
                    "Load test • {mhz}",
                    "Prueba en carga • {mhz}"
                ));
            }
        } else {
            ui.label(tr!(
                "Aguardando autorização e driver…",
                "Waiting for authorization and driver…",
                "Esperando autorización y controlador…"
            ));
        }
        if ui
            .button(tr!(
                "Parar e restaurar",
                "Stop and restore",
                "Detener y restaurar"
            ))
            .clicked()
            && let Err(e) = self.signals.send(STOP)
        {
            ui.label(e.to_string());
        }
    }
}

#[derive(Default)]
pub(in crate::performance) struct Panel {
    query: Option<JoinHandle<Result<Vec<Offer>>>>,
    offers: Vec<Offer>,
    pending: Option<(Board, Mode, i32, bool)>,
    consent: bool,
    jobs: Vec<Job>,
    profiles: profiles::Manager,
    message: String,
}
impl Panel {
    pub fn amd(&mut self, b: &super::amd::Board, mode: Mode) {
        match Job::launch(
            if matches!(mode, Mode::Efficiency | Mode::Combined) {
                format!("AMD ADLX • {}", b.name)
            } else {
                format!(
                    "AMD ADLX • {} • aguarde a conclusão do driver antes da restauração",
                    b.name
                )
            },
            b.key(),
            mode,
            false,
            b.power.clone(),
            b.device.clone(),
            None,
        ) {
            Ok(j) => self.jobs.push(j),
            Err(e) => self.message = e.to_string(),
        }
    }
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty() || self.profiles.waiting() || self.pending.is_some()
    }
    pub(super) fn login(&mut self) {
        self.profiles.load(true);
    }
    pub(in crate::performance) fn tick(&mut self, ctx: &egui::Context) {
        for job in &mut self.jobs {
            if job.login
                && !job.target_seen
                && !job.signals.sent(ACTIVE)
                && job.signals.sent(BASE + job.levels.len() - 1)
                && !job.signals.sent(STOP)
                && job.task.as_ref().is_some_and(|task| !task.is_finished())
            {
                job.target_seen = true;
                self.profiles.record("testing_target", job.replay.as_ref());
            }
            if !job.acknowledged && job.signals.sent(ACTIVE) {
                job.acknowledged = true;
                self.profiles.status(job, false);
            }
        }
        while let Some(i) = self
            .jobs
            .iter()
            .position(|j| j.task.as_ref().is_some_and(JoinHandle::is_finished))
        {
            let mut job = self.jobs.remove(i);
            let result = job.task.take().unwrap().join();
            self.profiles.status(&job, !matches!(result, Ok(Ok(_))));
            self.message = match result {
                Ok(Ok(_))
                    if matches!(job.mode, Mode::Efficiency | Mode::Combined)
                        && !job.signals.sent(ACTIVE)
                        && !job.signals.sent(STOP) =>
                {
                    let reason = job
                        .signals
                        .rejection()
                        .map(|(_, reason)| reason)
                        .unwrap_or_else(|| {
                            tr!(
                                "Sem ganho confirmado.",
                                "No confirmed gain.",
                                "Sin mejora confirmada."
                            )
                        });
                    tr!(
                        "{reason} Ajustes originais restaurados.",
                        "{reason} Original settings restored.",
                        "{reason} Ajustes originales restaurados."
                    )
                }
                Ok(Ok(_)) => tr!(
                    "Sessão encerrada • ajuste original confirmado.",
                    "Session ended • original setting verified.",
                    "Sesión finalizada • ajuste original verificado."
                ),
                Ok(Err(e)) => e.to_string(),
                Err(_) => tr!(
                    "Falha. Confira o clock.",
                    "Failure. Check clock.",
                    "Error. Comprueba el reloj."
                ),
            };
        }
        if self.profiles.waiting() && self.jobs.iter().all(|j| j.acknowledged) {
            match self.profiles.launch_next() {
                Ok(Some(job)) => self.jobs.push(job),
                Ok(None) => {}
                Err(e) => self.message = e.to_string(),
            }
        }
        if !self.jobs.is_empty() || self.profiles.waiting() {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        super::section(ui, "NVIDIA NVML • Intel IGCL");
        ui.weak(tr!("Um ajuste por sessão. Undervolt indisponível via NVML. Ventoinhas voltam ao controle automático ao parar.","One setting per session. NVML undervolt unavailable. Fans return to automatic control on stop.","Un ajuste por sesión. NVML sin undervolt. Los ventiladores vuelven al control automático al parar."));
        if self.query.as_ref().is_some_and(JoinHandle::is_finished) {
            match self
                .query
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(Error::other("NVML")))
            {
                Ok(list) if list.is_empty() => {
                    self.message = tr!(
                        "Nenhuma GPU compatível.",
                        "No compatible GPU.",
                        "No hay GPU compatible."
                    )
                }
                Ok(list) => self.offers = list,
                Err(e) => self.message = e.to_string(),
            }
        }
        self.profiles.show(ui, &mut self.jobs);
        if self.query.is_some() || !self.jobs.is_empty() || self.profiles.waiting() {
            ui.ctx().request_repaint_after(Duration::from_millis(300));
            if self.query.is_some() {
                crate::ui::motion::busy(ui);
            }
            for job in &self.jobs {
                job.show(ui);
            }
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            return;
        }
        if ui
            .button(tr!(
                "Consultar NVIDIA / Intel",
                "Check NVIDIA / Intel",
                "Consultar NVIDIA / Intel"
            ))
            .clicked()
        {
            self.message.clear();
            self.offers.clear();
            self.query = Some(std::thread::spawn(discover));
            ui.ctx().request_repaint();
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        for offer in &self.offers {
            ui.horizontal_wrapped(|ui| {
                ui.label(offer.board.label());
                for (mode, result) in offer.modes.iter().filter(|(mode, _)| mode.enabled()) {
                    let cap = result.as_ref().copied().unwrap_or(0);
                    let title = if result.is_ok() {
                        setting(
                            *mode,
                            cap,
                            offer.board.uuid.starts_with("IGCL-"),
                            offer.bytes,
                        )
                    } else {
                        super::mode_name(*mode)
                    };
                    let button = ui.add_enabled(result.is_ok(), egui::Button::new(title));
                    if let Err(e) = result {
                        button.on_disabled_hover_text(e.to_string());
                    } else if button.clicked() {
                        self.pending = Some((offer.board.clone(), *mode, cap, offer.bytes));
                        self.consent = false;
                    }
                }
            });
        }
        let Some((board, mode, cap, bytes)) = &self.pending else {
            return;
        };
        let mut cancel = false;
        let mut accept = false;
        let modal=egui::Modal::new(egui::Id::unique("confirm-geforce")).show(ui.ctx(),|ui|{
            ui.set_width(450.);
            ui.heading(board.label());
            ui.strong(setting(*mode,*cap,board.uuid.starts_with("IGCL-"),*bytes));
            if *mode==Mode::Combined {
                let mem=setting(Mode::Memory,*cap,board.uuid.starts_with("IGCL-"),*bytes);
                ui.label(format!("GPU +{cap} MHz • {mem}"));
                ui.label(tr!("Combina os dois clocks, potência até 20% menor e ventoinhas de 75 a 100%. Testa a VRAM e exige ao menos 95% do desempenho inicial com economia confirmada.","Combines both clocks, up to 20% lower power limits and 75–100% fans. Tests VRAM and requires at least 95% of baseline throughput with verified savings.","Combina ambos relojes, límites hasta un 20% menores y ventiladores al 75–100%. Prueba la VRAM y exige el 95% del rendimiento inicial con ahorro confirmado."));
                if board.uuid.starts_with("IGCL-"){ui.label(tr!("O driver Intel pode adiar a VRAM até reiniciar. Confira o perfil se o teste parar.","Intel may defer VRAM changes until reboot. Check the profile if testing stops.","Intel puede aplazar el cambio de VRAM hasta reiniciar. Comprueba el perfil si se detiene la prueba."));}
            } else if *mode==Mode::Efficiency{
                ui.label(tr!("Compara consumo e desempenho em Direct3D com limites até 20% menores. Mantém o melhor resultado confirmado com pelo menos 95% do desempenho inicial. Não altera tensão nem offsets.","Compares Direct3D performance and power at up to 20% lower limits. Keeps the best verified result with at least 95% of baseline throughput. Voltage and offsets stay unchanged.","Compara consumo y rendimiento Direct3D con límites hasta un 20% menores. Conserva el mejor resultado confirmado con al menos el 95% del rendimiento inicial. No modifica voltaje ni offsets."));
            }else if *mode==Mode::Fan{
                ui.label(tr!("Perfil crescente de 75 a 100%. Pode causar ruído. Mantenha o app aberto.","Rising fan profile from 75 to 100%. May cause noise. Keep the app open.","Perfil creciente de 75 a 100%. Puede producir ruido. Mantén la app abierta."));
            }else{
                ui.label(tr!("Teste Direct3D. Para de subir a 72 °C. Na Intel, a VRAM pode exigir reinício e ficar com ajuste pendente.","Direct3D test. Stops increasing at 72 °C. Intel VRAM may require a restart and retain a pending change.","Prueba Direct3D. Deja de subir a 72 °C. La VRAM Intel puede requerir reinicio y dejar un cambio pendiente."));
            }
            if matches!(mode,Mode::Efficiency|Mode::Combined){
                ui.label(tr!("A medição para aos 72 °C. Na sessão ativa, o app tenta restaurar o limite aos 78 °C, ao parar ou ao sair.","Measurement stops at 72 °C. In an active session, restoration is attempted at 78 °C, on stop or exit.","La medición se detiene a 72 °C. En sesión activa se intenta restaurar a 78 °C, al detener o salir."));
            }else{ui.label(tr!("Tenta restaurar a 78 °C, ao parar ou ao sair.","Attempts restoration at 78 °C, on stop or exit.","Intenta restaurar a 78 °C, al detener o salir."));}
            ui.label(tr!("O teste não garante estabilidade. Travamentos podem impedir a restauração. Desative outros ajustes antes de iniciar.","The test cannot guarantee stability. Crashes may prevent restoration. Disable other tuning first.","La prueba no garantiza estabilidad. Un bloqueo puede impedir la restauración. Desactiva otros ajustes."));
            ui.checkbox(&mut self.consent,tr!("Salvei meu trabalho e aceito o risco.","I saved my work and accept the risk.","Guardé mi trabajo y acepto el riesgo."));
            ui.horizontal(|ui|{
                cancel=ui.button(crate::l10n::t("Cancelar")).clicked();
                accept=ui.add_enabled(self.consent,egui::Button::new(tr!("Iniciar","Start","Iniciar"))).clicked();
            });
        });
        if cancel || modal.should_close() {
            self.pending = None
        } else if accept && self.consent {
            let (board, mode, _, bytes) = self.pending.take().unwrap();
            let levels = self
                .offers
                .iter()
                .find(|o| o.board == board)
                .map(|o| o.levels.clone())
                .unwrap_or_default();
            self.offers.clear();
            let device = Device::read(&board).ok();
            match Job::launch(board.label(), board.uuid, mode, bytes, levels, device, None) {
                Ok(job) => self.jobs.push(job),
                Err(e) => self.message = e.to_string(),
            }
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[derive(Default)]
    struct Mock {
        offset: Cell<i32>,
        fail: Cell<bool>,
        writes: Cell<usize>,
    }
    impl Control for Mock {
        fn read(&self) -> Result<Clock> {
            let mut c = Clock::default();
            c.max = 1000;
            c.value = self.offset.get();
            Ok(c)
        }
        fn set(&self, mhz: i32) -> Result<()> {
            self.writes.set(self.writes.get() + 1);
            self.offset.set(mhz);
            if self.fail.replace(false) {
                return Err(changed());
            }
            Ok(())
        }
    }
    fn session(gpu: &Mock) -> Session<'_> {
        Session {
            gpu,
            current: 0,
            previous: 0,
        }
    }
    fn pair() -> (Worker, Signals) {
        let key = getrandom::u64().unwrap();
        let ui = Signals::connect(key, true).unwrap();
        let worker = Worker {
            parent: owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, std::process::id()) })
                .unwrap(),
            signals: Signals::connect(key, false).unwrap(),
            replay: None,
            scan_lock: Default::default(),
        };
        (worker, ui)
    }
    #[test]
    fn rejection_signals_never_activate_a_profile() {
        for (signal, reason) in [
            (efficiency::LOW_RATE, "low_performance"),
            (efficiency::HIGH_DRAW, "insufficient_savings"),
            (efficiency::LOW_EFFICIENCY, "insufficient_efficiency"),
        ] {
            let (worker, ui) = pair();
            worker.signals.send(efficiency::CHOSEN + STEPS).unwrap();
            assert!(ui.rejection().is_none());
            worker.signals.send(signal).unwrap();
            assert_eq!(ui.rejection().unwrap().0, reason);
            assert!(!ui.sent(ACTIVE));
            assert!(!ui.sent(STOP));
        }
    }
    #[test]
    fn driver_range_and_external_offsets() {
        let gpu = Mock::default();
        let mut c = gpu.read().unwrap();
        assert_eq!(limit(c).unwrap(), 60);
        c.max = 37;
        assert_eq!(limit(c).unwrap(), 30);
        c.max = 14;
        assert!(limit(c).is_err());
        gpu.offset.set(-10);
        assert!(limit(gpu.read().unwrap()).is_err());
        assert!(session(&gpu).advance().is_err());
        assert_eq!(gpu.writes.get(), 0);
    }
    #[test]
    fn failed_write_and_foreign_change() {
        let gpu = Mock::default();
        gpu.fail.set(true);
        assert!(session(&gpu).advance().is_err());
        assert_eq!(gpu.offset.get(), 0);
        let mut s = session(&gpu);
        s.advance().unwrap();
        gpu.offset.set(43);
        assert!(s.restore().is_err());
        drop(s);
        assert_eq!(gpu.offset.get(), 43);
    }
    #[test]
    fn complete_sweep_and_stop() {
        let (worker, ui) = pair();
        let gpu = Mock::default();
        let mut s = session(&gpu);
        let mut batches = 0;
        worker
            .sweep(
                &mut s,
                60,
                || Ok(65),
                || Ok(true),
                |running| {
                    if running {
                        batches += 1
                    } else {
                        ui.send(STOP)?
                    }
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(batches, 5 * 12 * 4);
        assert!(ui.sent(ACTIVE));
        assert_eq!(gpu.offset.get(), 60);
        assert!(s.advance().is_err());
        s.restore().unwrap();
        assert_eq!(gpu.offset.get(), 0);
        assert_eq!(gpu.writes.get(), 5);
    }
    #[test]
    fn heat_bad_results_or_sensor_loss_restore() {
        for case in 0..4 {
            let (worker, ui) = pair();
            let gpu = Mock::default();
            let result = worker.sweep(
                &mut session(&gpu),
                60,
                || match (gpu.offset.get(), case) {
                    (15, 0) => Ok(78),
                    (15, 1) => Err(changed()),
                    _ => Ok(60),
                },
                || Ok(case != 2 || gpu.offset.get() == 0),
                |_| {
                    if case == 3 && gpu.offset.get() == 15 {
                        Err(changed())
                    } else {
                        Ok(())
                    }
                },
            );
            assert!(result.is_err());
            assert!(!ui.sent(ACTIVE));
            assert_eq!(gpu.writes.get(), 2);
            assert_eq!(gpu.offset.get(), 0);
        }
    }
    #[test]
    fn baseline_and_cancellation_block_writes() {
        for case in 0..3 {
            let (worker, ui) = pair();
            let gpu = Mock::default();
            let result = worker.sweep(
                &mut session(&gpu),
                60,
                || Ok(if case == 0 { 72 } else { 60 }),
                || Ok(case != 1),
                |_| if case == 2 { ui.send(STOP) } else { Ok(()) },
            );
            assert_eq!(result.is_ok(), case == 2);
            assert!(!ui.sent(ACTIVE));
            assert_eq!(gpu.writes.get(), 0);
        }
    }

    #[test]
    #[ignore = "local NVIDIA profile"]
    fn profile_preflight() {
        let d = Driver::open();
        if let Ok(d) = d {
            for c in d.cards().unwrap() {
                if crate::cache::processes()
                    .unwrap()
                    .contains("msiafterburner")
                {
                    let err = c.check_profile().unwrap_err();
                    println!("{err}");
                }
            }
        }
    }
}

#[test]
fn only_named_modes_cross_uac() {
    for id in ["IGCL-1", "ADLX-a", "GPU-123"] {
        for mode in [Mode::Core, Mode::Memory, Mode::Combined] {
            assert_eq!(
                parse_request(&format!("{}:{id}", mode as i32))
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::Unsupported
            );
        }
        assert_eq!(parse_request(&format!("3:{id}")).unwrap().0, Mode::Fan);
    }
    assert_eq!(parse_request("5:IGCL-1").unwrap().0, Mode::Efficiency);
    assert_eq!(parse_request("5:ADLX-a").unwrap().0, Mode::Efficiency);
    assert_eq!(parse_request("5:GPU-123").unwrap().0, Mode::Efficiency);
    assert!(parse_request("2:GPU-123").is_err());
    assert!(parse_request("4:ADLX-test").is_err());
    assert!(parse_request("1:unknown").is_err());
    assert!(parse_request("150:GPU-123").is_err());
    for mode in [Mode::Undervolt, Mode::Fan] {
        let input = format!("{}:IGCL-1", mode as i32);
        assert_eq!(parse_request(&input).unwrap(), (mode, "IGCL-1"));
    }
    assert_eq!(setting(Mode::Memory, MAX, true, false), "VRAM +200 MT/s");
    assert_eq!(
        setting(Mode::Memory, MAX, false, false),
        "VRAM • offset NVML +60 MHz"
    );
    assert_eq!(
        setting(Mode::Undervolt, MAX, true, false),
        "Undervolt −20 mV"
    );
}

#[test]
#[ignore = "Local NVIDIA hardware, no setting changes"]
fn stock_memory_and_fans() -> Result<()> {
    let driver = Driver::open()?;
    let cards = driver.cards()?;
    assert!(!cards.is_empty());
    for card in cards {
        let cap = nv_cap(&card, true)?;
        let n = fan_cap(&card)?;
        println!(
            "{} VRAM cap +{cap} MHz, {n} fan channels",
            card.board.label()
        );
        let mut load = Load::new(&card.board)?;
        for _ in 0..24 {
            thermal(card.temperature()?)?;
            load.memory_check()?;
            load.batch()?;
        }
        assert_eq!(card.offset(true)?.value, 0);
        assert_eq!(card.clock()?.value, 0);
        assert_eq!(fan_cap(&card)?, n);
    }
    Ok(())
}

#[test]
fn memory_targets_are_even_bounded_and_reversible() {
    for (index, raw) in [0, 14, 30, 44, 60].into_iter().enumerate() {
        let stage = index as i32 * STEP;
        assert_eq!(memory_target(stage), raw);
        let mut c = Clock::default();
        c.max = raw;
        c.value = raw;
        let mapped = memory_stage(c).unwrap();
        assert_eq!((mapped.max, mapped.value), (stage, stage));
        c.value += 1;
        assert!(memory_stage(c).is_err());
    }
}
