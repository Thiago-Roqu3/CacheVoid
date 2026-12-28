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
        if self.uuid.starts_with("ADLX-") {
            return format!("{} • ADLX {:08x}", self.name, self.bus);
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
        self.check_memory_ceiling(0)?;
        if crate::cache::processes()?.contains("msiafterburner") {
            return Err(io::Error::other(tr!(
                "Restaure o padrão e feche o MSI Afterburner.",
                "Restore defaults and close MSI Afterburner.",
                "Restaura los valores y cierra MSI Afterburner."
            )));
        }
        Ok(())
    }
    pub fn check_memory_ceiling(&self, offset: i32) -> io::Result<()> {
        let mut now = 0;
        let mut max = 0;
        // NVML_CLOCK_MEM. External V/F profiles can report zero P0 offsets.
        check(unsafe { (self.driver.freq)(self.dev, 2, &mut now) })?;
        check(unsafe { (self.driver.max_freq)(self.dev, 2, &mut max) })?;
        if !(0..=60).contains(&offset) || now > max.saturating_add(offset as u32) || max == 0 {
            return Err(io::Error::other(format!(
                "VRAM • {now} MHz / max {max} MHz"
            )));
        }
        Ok(())
    }
    pub fn clock(&self) -> io::Result<Clock> {
        self.offset(false)
    }
    pub fn offset(&self, memory: bool) -> io::Result<Clock> {
        let mut info = Clock::graphics(0);
        if memory {
            info.domain = 2;
        }
        check(unsafe { (self.driver.get)(self.dev, &mut info) })?;
        Ok(info)
    }
    pub fn write(&self, memory: bool, value: i32) -> io::Result<()> {
        let mut info = Clock::graphics(value);
        if memory {
            info.domain = 2;
        }
        check(unsafe { (self.driver.set)(self.dev, &mut info) })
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
    fn tr_memory_check(load: *mut c_void) -> i32;
    fn tr_load_check(load: *mut c_void, dispatches: u32) -> i32;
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
                } else if board.uuid.starts_with("ADLX-") {
                    0x1002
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
    pub fn memory_check(&mut self) -> io::Result<()> {
        if unsafe { tr_memory_check(self.0) } == 1 {
            Ok(())
        } else {
            Err(io::Error::other("Direct3D 11 • VRAM"))
        }
    }
    pub fn batch(&mut self) -> io::Result<()> {
        self.run_batch(1)
    }
    pub fn power_batch(&mut self) -> io::Result<()> {
        self.run_batch(12)
    }
    fn run_batch(&mut self, n: u32) -> io::Result<()> {
        if unsafe { tr_load_check(self.0, n) } == 1 {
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

// Optional exports. A driver without fan control must still support monitoring.
impl super::geforce::Fans for Card<'_> {
    fn count(&self) -> io::Result<u32> {
        unsafe {
            let dll = &self.driver._dll;
            let count = dll
                .get::<unsafe extern "C" fn(Device, *mut u32) -> Status>(b"nvmlDeviceGetNumFans")
                .map_err(io::Error::other)?;
            let range = dll
                .get::<unsafe extern "C" fn(Device, *mut u32, *mut u32) -> Status>(
                    b"nvmlDeviceGetMinMaxFanSpeed",
                )
                .map_err(io::Error::other)?;
            let _ = dll
                .get::<unsafe extern "C" fn(Device, u32, u32) -> Status>(
                    b"nvmlDeviceSetFanSpeed_v2",
                )
                .map_err(io::Error::other)?;
            let _ = dll
                .get::<unsafe extern "C" fn(Device, u32) -> Status>(
                    b"nvmlDeviceSetDefaultFanSpeed_v2",
                )
                .map_err(io::Error::other)?;
            let (mut n, mut min, mut max) = (0, 0, 0);
            check(count(self.dev, &mut n))?;
            check(range(self.dev, &mut min, &mut max))?;
            Ok(if min <= 75 && max >= 100 { n } else { 0 })
        }
    }
    fn state(&self, index: u32) -> io::Result<(bool, u32)> {
        unsafe {
            let read = |name: &[u8]| -> io::Result<u32> {
                let f = self
                    .driver
                    ._dll
                    .get::<unsafe extern "C" fn(Device, u32, *mut u32) -> Status>(name)
                    .map_err(io::Error::other)?;
                let mut value = 0;
                check(f(self.dev, index, &mut value))?;
                Ok(value)
            };
            let mode = read(b"nvmlDeviceGetFanControlPolicy_v2")?;
            if mode > 1 {
                return Err(io::ErrorKind::Unsupported.into());
            }
            let target = read(b"nvmlDeviceGetTargetFanSpeed")?;
            Ok((mode == 0, target))
        }
    }
    fn set_speed(&self, index: u32, speed: Option<u32>) -> io::Result<()> {
        unsafe {
            let dll = &self.driver._dll;
            if let Some(n) = speed {
                let f = dll
                    .get::<unsafe extern "C" fn(Device, u32, u32) -> Status>(
                        b"nvmlDeviceSetFanSpeed_v2",
                    )
                    .map_err(io::Error::other)?;
                check(f(self.dev, index, n))
            } else {
                let f = dll
                    .get::<unsafe extern "C" fn(Device, u32) -> Status>(
                        b"nvmlDeviceSetDefaultFanSpeed_v2",
                    )
                    .map_err(io::Error::other)?;
                check(f(self.dev, index))
            }
        }
    }
}

// Optional power-management entry points. NVML power figures are milliwatts.
// nvmlSample_t contains a timestamp and an eight-byte nvmlValue_t union.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PowerSample {
    timestamp: u64,
    value: u32,
    padding: u32,
}
type ReadPower = unsafe extern "C" fn(Device, *mut u32) -> Status;
type SetPower = unsafe extern "C" fn(Device, u32) -> Status;
type SamplePower =
    unsafe extern "C" fn(Device, u32, u64, *mut u32, *mut u32, *mut PowerSample) -> Status;
impl Card<'_> {
    fn power_value(&self, name: &[u8]) -> io::Result<u32> {
        let mut value = 0;
        unsafe {
            let read = self
                .driver
                ._dll
                .get::<ReadPower>(name)
                .map_err(io::Error::other)?;
            check(read(self.dev, &mut value))?;
        }
        Ok(value)
    }
    pub fn requested(&self) -> io::Result<u32> {
        self.power_value(b"nvmlDeviceGetPowerManagementLimit")
    }
    pub fn enforced(&self) -> io::Result<u32> {
        self.power_value(b"nvmlDeviceGetEnforcedPowerLimit")
    }
    pub fn bounds(&self) -> io::Result<(u32, u32, u32)> {
        let (mut low, mut high) = (0, 0);
        unsafe {
            let dll = &self.driver._dll;
            let _ = dll
                .get::<SetPower>(b"nvmlDeviceSetPowerManagementLimit")
                .map_err(io::Error::other)?;
            let range = dll
                .get::<unsafe extern "C" fn(Device, *mut u32, *mut u32) -> Status>(
                    b"nvmlDeviceGetPowerManagementLimitConstraints",
                )
                .map_err(io::Error::other)?;
            check(range(self.dev, &mut low, &mut high))?;
        }
        Ok((
            low,
            self.power_value(b"nvmlDeviceGetPowerManagementDefaultLimit")?,
            high,
        ))
    }
    pub fn set_power(&self, mw: u32) -> io::Result<()> {
        unsafe {
            let f = self
                .driver
                ._dll
                .get::<SetPower>(b"nvmlDeviceSetPowerManagementLimit")
                .map_err(io::Error::other)?;
            check(f(self.dev, mw))
        }
    }
    pub fn draw(&self, last: &mut u64) -> io::Result<f64> {
        // Some GeForce drivers expose only the timestamped TOTAL_POWER stream.
        let mut rows = [PowerSample::default(); 512];
        let mut count = rows.len() as u32;
        let mut kind = 0;
        let status = unsafe {
            match self.driver._dll.get::<SamplePower>(b"nvmlDeviceGetSamples") {
                Ok(read) => read(self.dev, 0, *last, &mut kind, &mut count, rows.as_mut_ptr()),
                Err(_) => 3,
            }
        };
        let mw = if status == 0 && kind == 1 && count > 0 && count <= rows.len() as u32 {
            let data = &rows[..count as usize];
            let mut total = 0u64;
            let mut newest = *last;
            for row in data {
                if row.timestamp <= *last || row.value == 0 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                newest = newest.max(row.timestamp);
                total += u64::from(row.value);
            }
            *last = newest;
            total as f64 / f64::from(count)
        } else if *last == 0 {
            f64::from(self.power_value(b"nvmlDeviceGetPowerUsage")?)
        } else {
            return Err(io::Error::other("NVML • sem amostras de potência recentes"));
        };
        if !(1.0..=2_000_000.0).contains(&mw) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(mw / 1000.)
    }
}
