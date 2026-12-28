//! AMD ADLX automatic modes and driver-managed fan floor. All driver calls run on one
//! dedicated background thread. Combined tuning uses bounded manual clocks only.
use amd_adlx::*;
use std::{
    ffi::CStr,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(i32)]
pub enum Mode {
    Core = 0,
    Memory = 1,
    Undervolt = 2,
    Fan = 3,
    Reset = 4,
    Efficiency = 5,
    Combined = 6,
}
impl Mode {
    // Keep previous profile formats readable and ADLX reset available.
    // The same allowlist applies to discovery, saved profiles and UAC.
    pub(super) fn enabled(self) -> bool {
        matches!(
            self,
            Self::Undervolt | Self::Fan | Self::Efficiency | Self::Reset
        )
    }
}
pub const MODES: [Mode; 3] = [Mode::Core, Mode::Memory, Mode::Undervolt];
#[derive(Clone, PartialEq, Debug)]
pub struct Board {
    pub name: String,
    pub integrated: bool,
    id: i32,
    pnp: String,
    pub factory: bool,
    pub supported: [bool; 3],
    fan: bool,
    pub power: Vec<u32>,
    pub(super) device: Option<super::geforce::profiles::Device>,
    combined: usize,
    pub active: Option<Mode>,
}
impl Board {
    pub fn key(&self) -> String {
        format!(
            "ADLX-{}-{}",
            self.id,
            crate::sha256_hex(self.pnp.as_bytes())
        )
    }
    pub fn allows(&self, mode: Mode) -> bool {
        if self.integrated && mode == Mode::Memory {
            return false;
        }
        match mode {
            Mode::Combined => {
                !self.integrated && self.combined > 1 && self.allows(Mode::Efficiency)
            }
            Mode::Efficiency => self.factory && self.active.is_none() && self.power.len() > 1,
            Mode::Fan => self.factory && self.active.is_none() && self.fan,
            Mode::Reset => !self.factory && self.active.is_some(),
            _ => {
                self.factory
                    && self.active.is_none()
                    && MODES
                        .iter()
                        .zip(self.supported)
                        .any(|(m, s)| s && *m == mode)
            }
        }
    }
}
type Result<T> = std::result::Result<T, String>;
fn check(code: i32) -> Result<()> {
    if code == ADLX_OK {
        Ok(())
    } else {
        Err(format!("AMD ADLX • {code}"))
    }
}

// Each interface owns one ADLX reference, released before AdlxHelper drops.
struct Owned<T>(*mut T, unsafe extern "system" fn(*mut T) -> adlx_long);
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        unsafe {
            (self.1)(self.0);
        }
    }
}
macro_rules! acquire {
    ($ty:ty,$init:expr) => {{
        let mut raw: *mut $ty = null_mut();
        check(($init)(&mut raw))?;
        if raw.is_null() {
            return Err("ADLX • interface indisponível".into());
        }
        Owned(raw, (*(*raw).pVtbl).Release)
    }};
}
#[path = "amd_graphics.rs"]
pub(super) mod graphics;
#[path = "amd_combined.rs"]
mod mix;
#[path = "amd_power.rs"]
mod power;
use super::geforce::efficiency;
// IGPUAutoTuning.h declares the completion listener as a single-method
// vtable. It has no reference counting. Both objects have static lifetime.
#[repr(C)]
struct Callback {
    done: unsafe extern "system" fn(*mut IADLXGPUAutoTuningCompleteListener, *mut c_void) -> u8,
}
#[repr(C)]
struct Listener {
    table: &'static Callback,
}
static COMPLETE: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn done(_: *mut IADLXGPUAutoTuningCompleteListener, _: *mut c_void) -> u8 {
    COMPLETE.store(true, Ordering::Release);
    1
}
static LISTENER: Listener = Listener {
    table: &Callback { done },
};

fn change(board: &Board, action: Option<&(Board, Mode)>) -> Result<Option<Mode>> {
    if let Some((expected, mode)) = action
        && expected.id == board.id
    {
        if board != expected || !board.allows(*mode) {
            return Err("AMD • estado alterado. Atualize a leitura.".into());
        }
        return Ok(Some(*mode));
    }
    Ok(None)
}
use super::sensors::{METRICS, Reading, acceptable};
use std::sync::{
    OnceLock,
    mpsc::{self, Sender},
};
enum Request {
    Graphics(Sender<Result<Vec<graphics::View>>>),
    Tune(Option<(Board, Mode)>, Sender<Result<Vec<Board>>>),
    Read(Sender<Vec<Reading>>),
}
// Keep the DLL and all ADLX interfaces on one thread. A timed-out tuning
// operation may still have a callback pending, so do not start another.
fn service() -> &'static Sender<Request> {
    static SERVICE: OnceLock<Sender<Request>> = OnceLock::new();
    SERVICE.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let helper = AdlxHelper::new()
                .map_err(|e| format!("ADLX indisponível ({e}) • AMD Software: Adrenalin Edition"));
            while let Ok(request) = rx.recv() {
                match request {
                    Request::Tune(action, reply) => {
                        let result = helper
                            .as_ref()
                            .map_err(Clone::clone)
                            .and_then(|h| tune(h, action, None));
                        let _ = reply.send(result);
                    }
                    Request::Graphics(reply) => {
                        let result = helper
                            .as_ref()
                            .map_err(Clone::clone)
                            .and_then(graphics::scan);
                        let _ = reply.send(result);
                    }
                    Request::Read(reply) => {
                        let data = helper
                            .as_ref()
                            .ok()
                            .and_then(|h| measure(h).ok())
                            .unwrap_or_default();
                        let _ = reply.send(data);
                    }
                }
            }
        });
        tx
    })
}
pub fn run(action: Option<(Board, Mode)>) -> Result<Vec<Board>> {
    if action.as_ref().is_some_and(|(_, mode)| !mode.enabled()) {
        return Err("AMD • modo indisponível".into());
    }
    let (tx, rx) = mpsc::channel();
    service()
        .send(Request::Tune(action, tx))
        .map_err(|_| "ADLX")?;
    rx.recv().map_err(|_| "ADLX")?
}
pub fn readings() -> Vec<Reading> {
    if !super::super::system_file("amdadlx64.dll").is_some_and(|p| p.is_file()) {
        return vec![];
    }
    let (tx, rx) = mpsc::channel();
    if service().send(Request::Read(tx)).is_err() {
        return vec![];
    }
    rx.recv().unwrap_or_default()
}
fn measure(helper: &AdlxHelper) -> Result<Vec<Reading>> {
    let sys = helper.system_services();
    // Query capability before each metric. No unsupported reading becomes zero.
    unsafe {
        let system = &*(*sys).pVtbl;
        let gpus = acquire!(IADLXGPUList, |out| (system.GetGPUs)(sys, out));
        let list = &*(*gpus.0).pVtbl;
        let perf = acquire!(IADLXPerformanceMonitoringServices, |out| (system
            .GetPerformanceMonitoringServices)(
            sys, out
        ));
        let api = &*(*perf.0).pVtbl;
        let mut rows = Vec::new();
        for i in (list.Begin)(gpus.0)..(list.End)(gpus.0) {
            let gpu = acquire!(IADLXGPU, |out| (list.At_GPUList)(gpus.0, i, out));
            let mut name = null();
            check(((*(*gpu.0).pVtbl).Name)(gpu.0, &mut name))?;
            if name.is_null() {
                continue;
            }
            let name = CStr::from_ptr(name).to_string_lossy().into_owned();
            let sample = (|| -> Result<Reading> {
                let caps = acquire!(IADLXGPUMetricsSupport, |out| (api.GetSupportedGPUMetrics)(
                    perf.0, gpu.0, out
                ));
                let current = acquire!(IADLXGPUMetrics, |out| (api.GetCurrentGPUMetrics)(
                    perf.0, gpu.0, out
                ));
                let c = &*(*caps.0).pVtbl;
                let m = &*(*current.0).pVtbl;
                let mut values = [None; METRICS];
                macro_rules! metric {
                    ($idx:expr,$supports:ident,$getter:ident) => {
                        let mut available = 0;
                        let mut data = Default::default();
                        if (c.$supports)(caps.0, &mut available) == ADLX_OK
                            && available != 0
                            && (m.$getter)(current.0, &mut data) == ADLX_OK
                        {
                            values[$idx] = acceptable($idx, data as f32);
                        }
                    };
                }
                metric!(0, IsSupportedGPUTemperature, GPUTemperature);
                metric!(1, IsSupportedGPUUsage, GPUUsage);
                metric!(2, IsSupportedGPUClockSpeed, GPUClockSpeed);
                metric!(3, IsSupportedGPUVRAMClockSpeed, GPUVRAMClockSpeed);
                metric!(4, IsSupportedGPUPower, GPUPower);
                metric!(6, IsSupportedGPUFanSpeed, GPUFanSpeed);
                metric!(7, IsSupportedGPUVRAM, GPUVRAM);
                Ok(Reading {
                    name,
                    source: "AMD ADLX",
                    values,
                })
            })();
            if let Ok(row) = sample
                && row.values.iter().any(Option::is_some)
            {
                rows.push(row);
            }
        }
        Ok(rows)
    }
}
static UNCERTAIN: AtomicBool = AtomicBool::new(false);
pub(super) fn session(key: &str, mode: Mode, w: &super::geforce::Worker) -> std::io::Result<()> {
    use std::io::Error;
    if !mode.enabled() {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    let h = AdlxHelper::new().map_err(|_| Error::other("ADLX"))?;
    let list = tune(&h, None, None).map_err(Error::other)?;
    let b = list
        .into_iter()
        .find(|x| x.allows(mode) && w.matches(&x.key(), key, || x.device.clone()))
        .ok_or(Error::other("ADLX • GPU"))?;
    let _adapter = super::geforce::adapter_lock(&b.key())?;
    if matches!(mode, Mode::Efficiency | Mode::Combined) {
        tune(&h, Some((b, mode)), Some(w)).map_err(Error::other)?;
        return Ok(());
    }
    crate::admin::confirm(&format!(
        "{} • ADLX. {}. Risco de falhas e perda de dados. A parada aguarda a conclusão do driver. Continuar?",
        b.name,
        super::mode_name(mode)
    ))?;
    if !w.stopped(0) {
        tune(&h, Some((b, mode)), Some(w)).map_err(Error::other)?;
    }
    Ok(())
}
fn tune(
    helper: &AdlxHelper,
    action: Option<(Board, Mode)>,
    worker: Option<&super::geforce::Worker>,
) -> Result<Vec<Board>> {
    if action.is_some() && UNCERTAIN.load(Ordering::Acquire) {
        return Err("Confirme o estado no AMD Software e reabra o TR Tweaks.".into());
    }
    let sys = helper.system_services();
    // The service and all children remain on this thread, never crossing the UI boundary.
    unsafe {
        let system = &*(*sys).pVtbl;
        let gpus = acquire!(IADLXGPUList, |out| (system.GetGPUs)(sys, out));
        let list = &*(*gpus.0).pVtbl;
        let services = acquire!(IADLXGPUTuningServices, |out| (system.GetGPUTuningServices)(
            sys, out
        ));
        let svc = &*(*services.0).pVtbl;
        let mut rows = Vec::new();
        for i in (list.Begin)(gpus.0)..(list.End)(gpus.0) {
            let handle = acquire!(IADLXGPU, |out| (list.At_GPUList)(gpus.0, i, out));
            let gpu = handle.0;
            let v = &*(*gpu).pVtbl;
            let mut kind = 0;
            check((v.Type)(gpu, &mut kind))?;
            let mut yes = 0;
            if !matches!(kind, GPUTYPE_DISCRETE | GPUTYPE_INTEGRATED) {
                continue;
            }
            let automatic =
                (svc.IsSupportedAutoTuning)(services.0, gpu, &mut yes) == ADLX_OK && yes != 0;
            let mut id = 0;
            let mut name = null();
            let mut pnp = null();
            check((v.UniqueId)(gpu, &mut id))?;
            check((v.Name)(gpu, &mut name))?;
            check((v.PNPString)(gpu, &mut pnp))?;
            if name.is_null() || pnp.is_null() {
                continue;
            }
            let name = CStr::from_ptr(name).to_string_lossy().into_owned();
            let pnp = CStr::from_ptr(pnp).to_string_lossy().into_owned();
            if pnp.is_empty() {
                continue;
            }
            let energy = power::Radeon::open(helper, &handle, &services, &name);
            let power = energy
                .as_ref()
                .ok()
                .and_then(|c| efficiency::limits(c).ok())
                .unwrap_or_default();
            let device = energy.as_ref().ok().and_then(|c| {
                super::geforce::profiles::Device::read(efficiency::Adapter::board(c)).ok()
            });
            if let Some((expected, Mode::Efficiency)) = &action {
                if expected.id != id {
                    continue;
                }
                if expected.pnp != pnp
                    || expected.name != name
                    || power != expected.power
                    || !expected.allows(Mode::Efficiency)
                {
                    return Err("ADLX • GPU ou perfil alterado".into());
                }
                let card = energy?;
                efficiency::run(worker.ok_or("ADLX • sessão")?, &card)
                    .map_err(|e| e.to_string())?;
                return Ok(vec![]);
            }
            let temperature = || -> Result<f64> {
                let perf = acquire!(IADLXPerformanceMonitoringServices, |out| (system
                    .GetPerformanceMonitoringServices)(
                    sys, out
                ));
                let api = &*(*perf.0).pVtbl;
                let current = acquire!(IADLXGPUMetrics, |out| (api.GetCurrentGPUMetrics)(
                    perf.0, gpu, out
                ));
                let mut temp = 0.;
                check(((*(*current.0).pVtbl).GPUTemperature)(current.0, &mut temp))?;
                if !(1.0..78.0).contains(&temp) {
                    return Err(format!("ADLX • {temp} °C"));
                }
                Ok(temp)
            };

            let fan = (|| -> Result<_> {
                let mut supported = 0;
                check((svc.IsSupportedManualFanTuning)(
                    services.0,
                    gpu,
                    &mut supported,
                ))?;
                if supported == 0 {
                    return Err("ADLX • fan".into());
                }
                let raw = acquire!(IADLXInterface, |out| (svc.GetManualFanTuning)(
                    services.0, gpu, out
                ));
                let iid = iid::wide("IADLXManualFanTuning");
                let fan = acquire!(
                    IADLXManualFanTuning,
                    |out: *mut *mut IADLXManualFanTuning| ((*(*raw.0).pVtbl).QueryInterface)(
                        raw.0,
                        iid.as_ptr(),
                        out.cast()
                    )
                );
                let f = &*(*fan.0).pVtbl;
                check((f.IsSupportedMinFanSpeed)(fan.0, &mut supported))?;
                if supported == 0 {
                    return Err("ADLX • fan".into());
                }
                let mut r = ADLX_IntRange {
                    minValue: 0,
                    maxValue: 0,
                    step: 0,
                };
                check((f.GetMinFanSpeedRange)(fan.0, &mut r))?;
                let mut value = 0;
                check((f.GetMinFanSpeed)(fan.0, &mut value))?;
                let next =
                    fan_floor(value, r.minValue, r.maxValue, r.step).ok_or("ADLX • fan range")?;
                Ok((fan, value, next))
            })()
            .ok();
            let clocks = if kind == GPUTYPE_DISCRETE && fan.is_some() && !power.is_empty() {
                mix::Clocks::open(&handle, &services).ok()
            } else {
                None
            };
            let floor = fan.as_ref().map(mix::Floor);
            let setup = match (&clocks, &energy, &floor) {
                (Some(c), Ok(card), Some(f)) => Some(c.setup(card, f)),
                _ => None,
            };
            let combined = setup
                .as_ref()
                .and_then(|s| s.plan().ok())
                .map_or(0, |v| v.len());
            if let Some((expected, Mode::Combined)) = &action {
                if expected.id != id {
                    continue;
                }
                if expected.pnp != pnp
                    || expected.name != name
                    || expected.power != power
                    || expected.combined != combined
                    || !expected.allows(Mode::Combined)
                {
                    return Err("ADLX • GPU ou perfil alterado".into());
                }
                setup
                    .ok_or("ADLX • controles")?
                    .run(worker.ok_or("ADLX • sessão")?)
                    .map_err(|e| e.to_string())?;
                return Ok(vec![]);
            }
            if !automatic && fan.is_none() && power.is_empty() {
                continue;
            }
            if !automatic || action.as_ref().is_some_and(|(_, m)| *m == Mode::Fan) {
                let mut factory = 0;
                check((svc.IsAtFactory)(services.0, gpu, &mut factory))?;
                let board = Board {
                    integrated: kind == GPUTYPE_INTEGRATED,
                    name: name.clone(),
                    pnp: pnp.clone(),
                    id,
                    factory: factory != 0,
                    supported: [false; 3],
                    active: None,
                    fan: fan.is_some(),
                    power: power.clone(),
                    device: device.clone(),
                    combined,
                };
                if let Some((expected, Mode::Fan)) = &action
                    && expected.id == id
                {
                    if board.key() != expected.key()
                        || !board.allows(Mode::Fan)
                        || temperature()? >= 72.
                        || crate::cache::processes()
                            .map_err(|_| "Processos")?
                            .contains("msiafterburner")
                    {
                        return Err("ADLX • verifique perfil e temperatura".into());
                    }
                    let w = worker.ok_or("ADLX • sessão")?;
                    let (fan, base, target) = fan.ok_or("ADLX • fan")?;
                    let f = &*(*fan.0).pVtbl;
                    let get = || -> Result<i32> {
                        let mut v = 0;
                        check((f.GetMinFanSpeed)(fan.0, &mut v))?;
                        Ok(v)
                    };
                    if w.stopped(0) {
                        return Ok(vec![board]);
                    }
                    if get()? != base {
                        return Err("ADLX • perfil alterado".into());
                    }
                    let result = (|| -> Result<()> {
                        check((f.SetMinFanSpeed)(fan.0, target))?;
                        if get()? != target {
                            return Err("ADLX • fan".into());
                        }
                        w.active().map_err(|_| "ADLX • sessão")?;
                        while !w.stopped(500) {
                            temperature()?;
                            if get()? != target {
                                return Err("ADLX • perfil alterado".into());
                            }
                        }
                        Ok(())
                    })();
                    retry_restore(|| {
                        if get()? == target {
                            check((f.SetMinFanSpeed)(fan.0, base))?
                        }
                        if get()? != base {
                            return Err("ADLX • confira a ventoinha".into());
                        }
                        Ok(())
                    })?;
                    result?;
                    return Ok(vec![board]);
                }
                rows.push(board);
                continue;
            }
            let interface = acquire!(IADLXInterface, |out| (svc.GetAutoTuning)(
                services.0, gpu, out
            ));
            let iid = iid::wide("IADLXGPUAutoTuning");
            let auto = acquire!(IADLXGPUAutoTuning, |out: *mut *mut IADLXGPUAutoTuning| {
                ((*(*interface.0).pVtbl).QueryInterface)(interface.0, iid.as_ptr(), out.cast())
            });
            let t = &*(*auto.0).pVtbl;
            let support = [
                t.IsSupportedOverclockGPU,
                t.IsSupportedOverclockVRAM,
                t.IsSupportedUndervoltGPU,
            ];
            let current = [
                t.IsCurrentOverclockGPU,
                t.IsCurrentOverclockVRAM,
                t.IsCurrentUndervoltGPU,
            ];
            let read = || -> Result<Board> {
                let mut factory = 0;
                check((svc.IsAtFactory)(services.0, gpu, &mut factory))?;
                let mut board = Board {
                    integrated: kind == GPUTYPE_INTEGRATED,
                    name: name.clone(),
                    pnp: pnp.clone(),
                    id,
                    factory: factory != 0,
                    supported: [false; 3],
                    fan: fan.is_some(),
                    power: power.clone(),
                    device: device.clone(),
                    combined,
                    active: None,
                };
                for (index, mode) in MODES.iter().enumerate() {
                    let mut available = 0;
                    if support[index](auto.0, &mut available) != ADLX_OK || available == 0 {
                        continue;
                    }
                    board.supported[index] = true;
                    let mut active = 0;
                    check(current[index](auto.0, &mut active))?;
                    if active != 0 {
                        if board.active.is_some() {
                            return Err("ADLX • modos simultâneos".into());
                        }
                        board.active = Some(*mode);
                    }
                }
                Ok(board)
            };
            let before = read()?;
            let mut fault = None;
            if let Some(mode) = change(&before, action.as_ref())? {
                if mode == Mode::Reset {
                    check((svc.ResetToFactory)(services.0, gpu))?;
                } else {
                    {
                        let w = worker.ok_or("ADLX • sessão")?;
                        if w.stopped(0)
                            || temperature()? >= 72.
                            || crate::cache::processes()
                                .map_err(|_| "Processos")?
                                .contains("msiafterburner")
                        {
                            return Err("ADLX • verifique temperatura e outros perfis".into());
                        }
                    }
                    let start = match mode {
                        Mode::Core => t.StartOverclockGPU,
                        Mode::Memory => t.StartOverclockVRAM,
                        Mode::Undervolt => t.StartUndervoltGPU,
                        Mode::Combined | Mode::Efficiency | Mode::Reset | Mode::Fan => {
                            unreachable!()
                        }
                    };
                    COMPLETE.store(false, Ordering::Release);
                    check(start(
                        auto.0,
                        std::ptr::addr_of!(LISTENER).cast_mut().cast(),
                    ))?;
                    let since = Instant::now();
                    while !COMPLETE.load(Ordering::Acquire) {
                        if fault.is_none() {
                            fault = temperature().err();
                        }
                        if since.elapsed() > Duration::from_secs(300) {
                            UNCERTAIN.store(true, Ordering::Release);
                            return Err("Tempo excedido. Confira o ajuste no AMD Software antes de repetir.".into());
                        }
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
                if let Some(w) = worker {
                    let result = (|| -> Result<()> {
                        if let Some(e) = fault {
                            return Err(e);
                        }
                        if read()?.active != Some(mode) {
                            return Err("ADLX • modo".into());
                        }
                        temperature()?;
                        w.active().map_err(|_| "ADLX • sessão")?;
                        while !w.stopped(500) {
                            temperature()?;
                            if read()?.active != Some(mode) {
                                return Err("ADLX • perfil alterado".into());
                            }
                        }
                        Ok(())
                    })();
                    let restored = retry_restore(|| {
                        let state = read()?;
                        if state.active == Some(mode) {
                            check((svc.ResetToFactory)(services.0, gpu))?
                        }
                        let restored = read()?;
                        if !restored.factory {
                            return Err("ADLX • verifique restauração".into());
                        }
                        Ok(restored)
                    })?;
                    result?;
                    return Ok(vec![restored]);
                }
                let after = read()?;
                if (mode == Mode::Reset && !after.factory)
                    || (mode != Mode::Reset && after.active != Some(mode))
                {
                    return Err("ADLX • confira o estado no AMD Software.".into());
                }
                return Ok(vec![after]);
            }
            rows.push(before);
        }
        if action.is_some() || rows.is_empty() {
            return Err("Nenhuma Radeon compatível disponível.".into());
        }
        Ok(rows)
    }
}
#[test]
fn changes_require_factory_and_matching_board() {
    let mut b = Board {
        integrated: false,
        name: "Radeon".into(),
        id: 12,
        pnp: "A".into(),
        factory: true,
        supported: [true, false, true],
        fan: true,
        power: vec![100, 95],
        device: None,
        combined: 2,
        active: None,
    };
    assert!(!b.allows(Mode::Reset) && !b.allows(Mode::Memory));
    assert!(b.allows(Mode::Efficiency));
    assert!(b.allows(Mode::Combined));
    b.integrated = true;
    assert!(!b.allows(Mode::Combined));
    assert!(b.allows(Mode::Efficiency));
    b.supported = [true; 3];
    assert!(b.allows(Mode::Core));
    assert!(!b.allows(Mode::Memory) && b.allows(Mode::Undervolt) && b.allows(Mode::Fan));
    b.integrated = false;
    let request = (b.clone(), Mode::Core);
    assert_eq!(change(&b, Some(&request)), Ok(Some(Mode::Core)));
    b.pnp = "B".into();
    assert!(change(&b, Some(&request)).is_err());
    b.factory = false;
    assert!(!b.allows(Mode::Efficiency));
    assert!(!b.allows(Mode::Reset) && !b.allows(Mode::Core));
    b.active = Some(Mode::Core);
    assert!(b.allows(Mode::Reset) && !b.allows(Mode::Undervolt));
}

// Raise the minimum by up to 10% of the driver's range. Preserve automatic
// ramp-up, including devices whose range is expressed in RPM.
fn fan_floor(base: i32, min: i32, max: i32, step: i32) -> Option<i32> {
    if min < 0 || base < min || max <= base || step <= 0 || (base - min) % step != 0 {
        return None;
    }
    let steps = ((max - min) / 10 / step).max(1).min((max - base) / step);
    (steps > 0).then(|| base + steps * step)
}
#[test]
fn fan_ranges() {
    assert_eq!(fan_floor(30, 20, 100, 2), Some(38));
    assert_eq!(fan_floor(1000, 500, 3000, 50), Some(1250));
    assert_eq!(fan_floor(100, 0, 100, 1), None);
    assert_eq!(fan_floor(50, 0, 100, 0), None);
}

fn retry_restore<T>(mut attempt: impl FnMut() -> Result<T>) -> Result<T> {
    for _ in 0..2 {
        if let Ok(value) = attempt() {
            return Ok(value);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    attempt()
}
