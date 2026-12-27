//! NVML ABI from NVIDIA's nvml.h. Resolve only from the system driver.
use crate::localized as tr;
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
use std::{
    ffi::{CStr, c_void},
    io,
};

type Device = *mut c_void;
type Status = i32;
type Text = unsafe extern "C" fn(Device, *mut u8, u32) -> Status;
type ClockFn = unsafe extern "C" fn(Device, *mut Clock) -> Status;
#[repr(C)]
#[derive(Default)]
struct Pci {
    legacy: [u8; 16],
    domain: u32,
    bus: u32,
    slot: u32,
    id: u32,
    subsystem: u32,
    address: [u8; 32],
}
#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Clock {
    version: u32,
    domain: u32,
    state: u32,
    pub value: i32,
    pub min: i32,
    pub max: i32,
}
impl Clock {
    fn graphics(value: i32) -> Self {
        // NVML_CLOCK_GRAPHICS = 0, NVML_PSTATE_0 = 0.
        Self {
            version: (1 << 24) | size_of::<Self>() as u32,
            value,
            ..Default::default()
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Board {
    pub name: String,
    pub uuid: String,
    pub bus: u32,
    pub slot: u32,
}
impl Board {
    pub fn label(&self) -> String {
        if self.uuid.starts_with("IGCL-") {
            return format!("{} • IGCL {:08x}", self.name, self.bus);
        }
        format!("{} • PCI {:02x}:{:02x}.0", self.name, self.bus, self.slot)
    }
}
pub(super) struct Driver {
    shutdown: unsafe extern "C" fn() -> Status,
    count: unsafe extern "C" fn(*mut u32) -> Status,
    device: unsafe extern "C" fn(u32, *mut Device) -> Status,
    name: Text,
    uuid: Text,
    pci: unsafe extern "C" fn(Device, *mut Pci) -> Status,
    get: ClockFn,
    set: ClockFn,
    temp: unsafe extern "C" fn(Device, u32, *mut u32) -> Status,
    freq: unsafe extern "C" fn(Device, u32, *mut u32) -> Status,
    max_freq: unsafe extern "C" fn(Device, u32, *mut u32) -> Status,
    state: unsafe extern "C" fn(Device, *mut u32) -> Status,
    util: unsafe extern "C" fn(Device, *mut [u32; 2]) -> Status,
    _dll: Library,
}
fn check(code: Status) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("NVML • {code}")))
    }
}
impl Drop for Driver {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
        }
    }
}
impl Driver {
    pub fn open() -> io::Result<Self> {
        let err = |_: libloading::Error| {
            io::Error::other(tr!(
                "NVML indisponível. Verifique o driver NVIDIA.",
                "NVML unavailable. Check the NVIDIA driver.",
                "NVML no disponible. Comprueba el controlador NVIDIA."
            ))
        };
        let path = super::super::system_file("nvml.dll").ok_or(io::ErrorKind::NotFound)?;
        // Function pointer types match the versioned entry points. The module
        // stays loaded until shutdown, including all borrowed Card handles.
        unsafe {
            let dll = Library::load_with_flags(path, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(err)?;
            macro_rules! sym {
                ($name:literal) => {
                    *dll.get($name).map_err(err)?
                };
            }
            let init: unsafe extern "C" fn() -> Status = sym!(b"nvmlInit_v2");
            let shutdown = sym!(b"nvmlShutdown");
            let count = sym!(b"nvmlDeviceGetCount_v2");
            let device = sym!(b"nvmlDeviceGetHandleByIndex_v2");
            let name = sym!(b"nvmlDeviceGetName");
            let uuid = sym!(b"nvmlDeviceGetUUID");
            let pci = sym!(b"nvmlDeviceGetPciInfo_v3");
            let get = sym!(b"nvmlDeviceGetClockOffsets");
            let set = sym!(b"nvmlDeviceSetClockOffsets");
            let temp = sym!(b"nvmlDeviceGetTemperature");
            let freq = sym!(b"nvmlDeviceGetClockInfo");
            let max_freq = sym!(b"nvmlDeviceGetMaxClockInfo");
            let state = sym!(b"nvmlDeviceGetPerformanceState");
            let util = sym!(b"nvmlDeviceGetUtilizationRates");
            check(init())?;
            Ok(Self {
                shutdown,
                count,
                device,
                name,
                uuid,
                pci,
                get,
                set,
                temp,
                freq,
                max_freq,
                state,
                util,
                _dll: dll,
            })
        }
    }
    pub fn cards(&self) -> io::Result<Vec<Card<'_>>> {
        let mut count = 0;
        check(unsafe { (self.count)(&mut count) })?;
        let mut cards = Vec::new();
        for i in 0..count {
            let mut dev = std::ptr::null_mut();
            check(unsafe { (self.device)(i, &mut dev) })?;
            let text = |f: Text| -> io::Result<String> {
                let mut buf = [0u8; 128];
                check(unsafe { f(dev, buf.as_mut_ptr(), 128) })?;
                Ok(CStr::from_bytes_until_nul(&buf)
                    .map_err(io::Error::other)?
                    .to_string_lossy()
                    .into_owned())
            };
            let name = text(self.name)?;
            if !name.contains("GeForce") {
                continue;
            }
            let uuid = text(self.uuid)?;
            let mut pci = Pci::default();
            check(unsafe { (self.pci)(dev, &mut pci) })?;
            if !uuid.starts_with("GPU-")
                || pci.domain != 0
                || !CStr::from_bytes_until_nul(&pci.address)
                    .is_ok_and(|x| x.to_bytes().ends_with(b".0"))
            {
                continue;
            }
            cards.push(Card {
                driver: self,
                dev,
                board: Board {
                    name,
                    uuid,
                    bus: pci.bus,
                    slot: pci.slot,
                },
            });
        }
        Ok(cards)
    }
}
pub(super) struct Card<'a> {
    driver: &'a Driver,
    dev: Device,
    pub board: Board,
}
impl Card<'_> {
    pub fn check_profile(&self) -> io::Result<()> {
        let mut now = 0;
        let mut max = 0;
        // NVML_CLOCK_MEM. External V/F profiles can report zero P0 offsets.
        check(unsafe { (self.driver.freq)(self.dev, 2, &mut now) })?;
        check(unsafe { (self.driver.max_freq)(self.dev, 2, &mut max) })?;
        if now > max || max == 0 {
            return Err(io::Error::other(format!(
                "VRAM • {now} MHz / max {max} MHz"
            )));
        }
        if crate::cache::processes()?.contains("msiafterburner") {
            return Err(io::Error::other(tr!(
                "Restaure o padrão e feche o MSI Afterburner.",
                "Restore defaults and close MSI Afterburner.",
                "Restaura los valores y cierra MSI Afterburner."
            )));
        }
        Ok(())
    }
    pub fn clock(&self) -> io::Result<Clock> {
        let mut info = Clock::graphics(0);
        check(unsafe { (self.driver.get)(self.dev, &mut info) })?;
        Ok(info)
    }
    pub fn write(&self, value: i32) -> io::Result<()> {
        check(unsafe { (self.driver.set)(self.dev, &mut Clock::graphics(value)) })
    }
    pub fn temperature(&self) -> io::Result<u32> {
        let mut t = 0;
        check(unsafe { (self.driver.temp)(self.dev, 0, &mut t) })?;
        Ok(t)
    }
    pub fn loaded(&self) -> io::Result<bool> {
        let mut state = 0;
        let mut util = [0; 2];
        check(unsafe { (self.driver.state)(self.dev, &mut state) })?;
        check(unsafe { (self.driver.util)(self.dev, &mut util) })?;
        Ok(state == 0 && (50..=100).contains(&util[0]))
    }
}

unsafe extern "C" {
    fn tr_load_create(bus: u32, slot: u32, vendor: u32) -> *mut c_void;
    fn tr_load_check(load: *mut c_void) -> i32;
    fn tr_load_destroy(load: *mut c_void);
}
pub(super) struct Load(*mut c_void);
impl Load {
    pub fn new(board: &Board) -> io::Result<Self> {
        let ptr = unsafe {
            tr_load_create(
                board.bus,
                board.slot,
                if board.uuid.starts_with("IGCL-") {
                    0x8086
                } else {
                    0x10de
                },
            )
        };
        if ptr.is_null() {
            return Err(io::Error::other("Direct3D 11 • PCI / Shader Model 5"));
        }
        Ok(Self(ptr))
    }
    pub fn batch(&mut self) -> io::Result<()> {
        if unsafe { tr_load_check(self.0) } == 1 {
            Ok(())
        } else {
            Err(io::Error::other("Direct3D 11 • GPU ≠ CPU / device lost"))
        }
    }
}
impl Drop for Load {
    fn drop(&mut self) {
        unsafe { tr_load_destroy(self.0) }
    }
}

#[test]
#[ignore = "Real GeForce, stock clocks only"]
fn stock_workload() -> io::Result<()> {
    let driver = Driver::open()?;
    let cards = driver.cards()?;
    assert!(!cards.is_empty());
    for card in cards {
        println!("{} {:?}", card.board.label(), card.clock()?);
        assert_eq!(card.clock()?.value, 0);
        let mut load = Load::new(&card.board)?;
        let mut good = 0;
        for _ in 0..12 {
            let start = std::time::Instant::now();
            let temp = card.temperature()?;
            assert!((1..70).contains(&temp));
            let mut batches = 0;
            while start.elapsed().as_millis() < 1000 {
                load.batch()?;
                batches += 1
            }
            let loaded = card.loaded()?;
            good += u32::from(loaded);
            println!("{temp} °C, {batches} batches, P0 + load: {loaded}");
        }
        assert_eq!(card.clock()?.value, 0);
        assert_eq!(good, 12);
    }
    Ok(())
}
