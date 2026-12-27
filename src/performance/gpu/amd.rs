//! AMD-provided ADLX automatic modes only. All driver calls run on one
//! dedicated background thread. Never pass clocks or voltages to the driver.
use amd_adlx::*;
use std::{
    ffi::CStr,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Core,
    Memory,
    Undervolt,
    Reset,
}
pub const MODES: [Mode; 3] = [Mode::Core, Mode::Memory, Mode::Undervolt];
#[derive(Clone, PartialEq, Debug)]
pub struct Board {
    pub name: String,
    id: i32,
    pnp: String,
    pub factory: bool,
    pub supported: [bool; 3],
    pub active: Option<Mode>,
}
impl Board {
    pub fn allows(&self, mode: Mode) -> bool {
        match mode {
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
                            .and_then(|h| tune(h, action));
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
fn tune(helper: &AdlxHelper, action: Option<(Board, Mode)>) -> Result<Vec<Board>> {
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
            if kind != GPUTYPE_DISCRETE
                || (svc.IsSupportedAutoTuning)(services.0, gpu, &mut yes) != ADLX_OK
                || yes == 0
            {
                continue;
            }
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
                    name: name.clone(),
                    pnp: pnp.clone(),
                    id,
                    factory: factory != 0,
                    supported: [false; 3],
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
            if let Some(mode) = change(&before, action.as_ref())? {
                if mode == Mode::Reset {
                    check((svc.ResetToFactory)(services.0, gpu))?;
                } else {
                    let start = match mode {
                        Mode::Core => t.StartOverclockGPU,
                        Mode::Memory => t.StartOverclockVRAM,
                        Mode::Undervolt => t.StartUndervoltGPU,
                        Mode::Reset => unreachable!(),
                    };
                    COMPLETE.store(false, Ordering::Release);
                    check(start(
                        auto.0,
                        std::ptr::addr_of!(LISTENER).cast_mut().cast(),
                    ))?;
                    let since = Instant::now();
                    while !COMPLETE.load(Ordering::Acquire) {
                        if since.elapsed() > Duration::from_secs(300) {
                            UNCERTAIN.store(true, Ordering::Release);
                            return Err("Tempo excedido. Confira o ajuste no AMD Software antes de repetir.".into());
                        }
                        std::thread::sleep(Duration::from_millis(200));
                    }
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
            return Err("Nenhuma Radeon dedicada compatível disponível.".into());
        }
        Ok(rows)
    }
}
#[test]
fn changes_require_factory_and_matching_board() {
    let mut b = Board {
        name: "Radeon".into(),
        id: 12,
        pnp: "A".into(),
        factory: true,
        supported: [true, false, true],
        active: None,
    };
    assert!(!b.allows(Mode::Reset) && !b.allows(Mode::Memory));
    let request = (b.clone(), Mode::Core);
    assert_eq!(change(&b, Some(&request)), Ok(Some(Mode::Core)));
    b.pnp = "B".into();
    assert!(change(&b, Some(&request)).is_err());
    b.factory = false;
    assert!(!b.allows(Mode::Reset) && !b.allows(Mode::Core));
    b.active = Some(Mode::Core);
    assert!(b.allows(Mode::Reset) && !b.allows(Mode::Undervolt));
}
