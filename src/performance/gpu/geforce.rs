//! Session-only graphics tuning. Only the UAC worker may change clocks.
//! It owns the rollback guard and watches the UI process even off the GPU tab.
#[path = "intel.rs"]
mod intel;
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
        for i in 0..=ACTIVE {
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
    fn sent(&self, index: usize) -> bool {
        unsafe { WaitForSingleObject(self.0[index].as_raw_handle(), 0) != WAIT_TIMEOUT }
    }
}

trait Control {
    fn read(&self) -> Result<Clock>;
    fn set(&self, mhz: i32) -> Result<()>;
}
impl Control for Card<'_> {
    fn read(&self) -> Result<Clock> {
        self.clock()
    }
    fn set(&self, mhz: i32) -> Result<()> {
        self.write(mhz)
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
        let c = self.verify()?;
        let next = self.current + STEP;
        if next > MAX || next > c.max || c.min > 0 {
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
    parent: OwnedHandle,
    signals: Signals,
}
impl Worker {
    pub(super) fn active(&self) -> Result<()> {
        self.signals.send(ACTIVE)
    }
    pub(super) fn stopped(&self, ms: u32) -> bool {
        let handles = [
            self.parent.as_raw_handle(),
            self.signals.0[STOP].as_raw_handle(),
        ];
        unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, ms) != WAIT_TIMEOUT }
    }
    fn scan(&self, card: &Card<'_>, s: &mut Session<'_>, cap: i32) -> Result<()> {
        if self.stopped(0) {
            return Ok(());
        }
        card.check_profile()?;
        let mut load = Some(Load::new(&card.board)?);
        self.sweep(
            s,
            cap,
            || card.temperature(),
            || {
                card.check_profile()?;
                card.loaded()
            },
            |running| {
                if running {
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
                return Err(Error::other("GPU • / carga < 50%"));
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
            s.verify()?;
        }
        Ok(())
    }
}

pub(crate) fn run(uuid: String, pid: u32, key: u64) -> Result<()> {
    let worker = Worker {
        parent: owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) })?,
        signals: Signals::connect(key, false)?,
    };
    let _lock = owned(unsafe {
        CreateMutexW(
            std::ptr::null(),
            0,
            windows_sys::w!("Global\\TRTweaks-GeForce-Tuning"),
        )
    })?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if uuid.starts_with("ADLX-") {
        return super::amd::integrated(&uuid, &worker);
    }
    if uuid.starts_with("IGCL-") {
        return intel::Intel::cards()
            .find(|c| c.board.uuid == uuid)
            .ok_or(io::ErrorKind::NotFound)?
            .run(&worker);
    }
    let driver = Driver::open()?;
    let card = driver
        .cards()?
        .into_iter()
        .find(|c| c.board.uuid == uuid)
        .ok_or(io::ErrorKind::NotFound)?;
    card.check_profile()?;
    let cap = limit(card.clock()?)?;
    admin::confirm(&format!(
        "{}\nOverclock do núcleo de 0 até +{cap} MHz. Teste sob carga e ajuste até sair do TR Tweaks. Pode causar travamentos e perda de dados. Salve seu trabalho e desative outros perfis.",
        card.board.label()
    ))?;
    if limit(card.clock()?)? != cap {
        return Err(changed());
    }
    let initial = card.temperature()?;
    thermal(initial)?;
    if initial >= 72 {
        return Err(Error::other(format!("GPU • {initial} °C ≥ 72 °C")));
    }
    let mut session = Session {
        gpu: &card,
        current: 0,
        previous: 0,
    };
    let outcome = worker.scan(&card, &mut session, cap);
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
    restored.map_err(|e|Error::other(format!("Não foi possível confirmar a restauração do clock. Confira a GPU antes de continuar. {e}")))?;
    outcome
}

struct Offer {
    board: Board,
    cap: Result<i32>,
}
fn discover() -> Result<Vec<Offer>> {
    let mut list: Vec<_> = intel::Intel::cards()
        .map(|c| Offer {
            cap: c.cap(),
            board: c.board.clone(),
        })
        .collect();
    match nvidia_offers() {
        Ok(rows) => list.extend(rows),
        Err(e) if list.is_empty() => return Err(e),
        Err(_) => {}
    }
    Ok(list)
}
fn nvidia_offers() -> Result<Vec<Offer>> {
    let driver = Driver::open()?;
    Ok(driver
        .cards()?
        .into_iter()
        .map(|c| Offer {
            cap: c.check_profile().and_then(|_| c.clock()).and_then(limit),
            board: c.board,
        })
        .collect())
}
struct Job {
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
    fn start(board: Board) -> Result<Self> {
        Self::launch(board.label(), board.uuid)
    }
    fn launch(label: String, uuid: String) -> Result<Self> {
        let key = getrandom::u64().map_err(|_| Error::other("RNG"))?;
        let signals = Signals::connect(key, true)?;

        let task = std::thread::Builder::new()
            .spawn(move || admin::request(admin::Task::GeForce(uuid, std::process::id(), key)))?;
        Ok(Self {
            label,
            signals,
            task: Some(task),
        })
    }
    fn show(&self, ui: &mut egui::Ui) {
        ui.label(&self.label);
        let phase = (BASE..ACTIVE).rev().find(|&i| self.signals.sent(i));
        if self.signals.sent(STOP) {
            ui.label(tr!(
                "Parando e verificando o clock…",
                "Stopping and verifying clock…",
                "Deteniendo y verificando el reloj…"
            ));
            return;
        }
        if self.label.starts_with("AMD ADLX") {
            ui.label(if self.signals.sent(ACTIVE) {
                "ADLX • ativo"
            } else {
                "ADLX • aguardando confirmação ou ajuste"
            });
        } else if let Some(stage) = phase {
            let mhz = (stage - BASE) as i32 * STEP;
            if self.signals.sent(ACTIVE) {
                ui.colored_label(
                    super::CYAN,
                    tr!(
                        "Ativo nesta sessão • +{mhz} MHz",
                        "Active this session • +{mhz} MHz",
                        "Activo en esta sesión • +{mhz} MHz"
                    ),
                );
            } else {
                ui.spinner();
                ui.label(tr!(
                    "Teste em carga • +{mhz} MHz",
                    "Load test • +{mhz} MHz",
                    "Prueba en carga • +{mhz} MHz"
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
pub(super) struct Panel {
    query: Option<JoinHandle<Result<Vec<Offer>>>>,
    offers: Vec<Offer>,
    pending: Option<(Board, i32)>,
    consent: bool,
    job: Option<Job>,
    message: String,
}
impl Panel {
    pub fn amd(&mut self, b: &super::amd::Board) {
        match Job::launch(
            format!(
                "AMD ADLX • {} • aguarde a conclusão do driver antes da restauração",
                b.name
            ),
            b.key(),
        ) {
            Ok(j) => self.job = Some(j),
            Err(e) => self.message = e.to_string(),
        }
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.pending.is_some()
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        super::section(ui, "NVIDIA NVML • Intel IGCL");
        ui.weak(tr!(
            "Núcleo • passos de 15 MHz até +60 MHz. Sem alteração de tensão, potência ou VRAM.",
            "GPU core • 15 MHz steps up to +60 MHz. No voltage, power or VRAM changes.",
            "Núcleo • pasos de 15 MHz hasta +60 MHz. Sin cambios de voltaje, potencia o VRAM."
        ));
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
        if self
            .job
            .as_ref()
            .is_some_and(|j| j.task.as_ref().is_some_and(JoinHandle::is_finished))
        {
            let mut job = self.job.take().unwrap();
            self.message = match job.task.take().unwrap().join() {
                Ok(Ok(_)) => tr!(
                    "Sessão encerrada • offset original confirmado.",
                    "Session ended • original offset verified.",
                    "Sesión finalizada • offset original verificado."
                ),
                Ok(Err(e)) => e.to_string(),
                Err(_) => tr!(
                    "Falha. Confira o clock.",
                    "Failure. Check clock.",
                    "Error. Comprueba el reloj."
                ),
            };
        }
        if self.query.is_some() || self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(300));
            if let Some(job) = &self.job {
                job.show(ui)
            } else {
                ui.spinner();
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
                match &offer.cap {
                    Ok(cap) => {
                        if ui
                            .button(tr!(
                                "Overclock automático • até +{cap} MHz",
                                "Auto overclock • up to +{cap} MHz",
                                "Overclock automático • hasta +{cap} MHz"
                            ))
                            .clicked()
                        {
                            self.pending = Some((offer.board.clone(), *cap));
                            self.consent = false;
                        }
                    }
                    Err(e) => {
                        ui.weak(e.to_string());
                    }
                }
            });
        }
        let Some((board, cap)) = &self.pending else {
            return;
        };
        let mut cancel = false;
        let mut accept = false;
        let modal=egui::Modal::new(egui::Id::unique("confirm-geforce")).show(ui.ctx(),|ui|{
            ui.set_width(450.);
            ui.heading(board.label());
            ui.label(tr!("Teste Direct3D em carga até +{cap} MHz. Para de subir a 72 °C e tenta restaurar a 78 °C, ao parar ou ao sair. Mantenha o app aberto.","Direct3D load test up to +{cap} MHz. Stops increasing at 72 °C and attempts to restore at 78 °C, on stop or exit. Keep the app open.","Prueba Direct3D hasta +{cap} MHz. Deja de subir a 72 °C e intenta restaurar a 78 °C, al detener o salir. Mantén la app abierta."));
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
            let (board, _) = self.pending.take().unwrap();
            self.offers.clear();
            match Job::start(board) {
                Ok(job) => self.job = Some(job),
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
        };
        (worker, ui)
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
