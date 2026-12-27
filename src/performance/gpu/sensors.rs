//! Read-only MSI Afterburner MAHM v2 snapshot and NVIDIA System32 fallback.
use super::super::system_file;
use std::os::windows::process::CommandExt;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Memory::*,
};

pub const METRICS: usize = 10;
pub const UNITS: [&str; METRICS] = ["°C", "%", "MHz", "MHz", "W", "%", "RPM", "MB", "FPS", "ms"];
const SOURCES: [u32; METRICS] = [0, 0x30, 0x20, 0x22, 0x61, 0x10, 0x11, 0x31, 0x50, 0x51];
pub type Values = [Option<f32>; METRICS];
#[derive(Clone)]
pub struct Reading {
    pub name: String,
    pub source: &'static str,
    pub values: Values,
}
pub(super) fn acceptable(i: usize, x: f32) -> Option<f32> {
    let max = [
        200., 100., 20000., 100000., 3000., 100., 50000., 1_000_000., 100000., 60000.,
    ];
    (x.is_finite() && (0.0..=max[i]).contains(&x)).then_some(x)
}
fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}
#[derive(PartialEq, Debug)]
struct Layout {
    head: usize,
    count: usize,
    step: usize,
    gpus: usize,
    gstep: usize,
}
impl Layout {
    fn from(data: &[u8]) -> Option<Self> {
        if word(data, 0)? != u32::from_be_bytes(*b"MAHM") || word(data, 4)? != 0x20000 {
            return None;
        }
        let l = Self {
            head: word(data, 8)? as usize,
            count: word(data, 12)? as usize,
            step: word(data, 16)? as usize,
            gpus: word(data, 24)? as usize,
            gstep: word(data, 28)? as usize,
        };
        ((32..=4096).contains(&l.head)
            && (1..=2048).contains(&l.count)
            && (1324..=4096).contains(&l.step)
            && (1..=32).contains(&l.gpus)
            && (1304..=4096).contains(&l.gstep))
        .then_some(l)
    }
    fn size(&self) -> usize {
        self.head + self.count * self.step + self.gpus * self.gstep
    }
}
fn parse(data: &[u8], now: u64) -> Option<Vec<Reading>> {
    let l = Layout::from(data)?;
    if l.size() > data.len() || now.abs_diff(word(data, 20)? as u64) > 10 {
        return None;
    }
    let mut list = Vec::new();
    for i in 0..l.gpus {
        let off = l.head + l.count * l.step + i * l.gstep + 520;
        let bytes = data[off..off + 260].split(|b| *b == 0).next()?;
        let name = String::from_utf8_lossy(bytes).trim().to_owned();
        list.push(Reading {
            name: if name.is_empty() {
                format!("GPU {}", i + 1)
            } else {
                name
            },
            source: "MSI Afterburner",
            values: [None; METRICS],
        });
    }
    for i in 0..l.count {
        let off = l.head + i * l.step;
        let id = word(data, off + 1320)?;
        let Some(k) = SOURCES.iter().position(|s| *s == id) else {
            continue;
        };
        let v = acceptable(k, f32::from_bits(word(data, off + 1300)?));
        let gpu = word(data, off + 1316)?;
        if gpu == u32::MAX && k >= 8 {
            for row in &mut list {
                row.values[k] = v;
            }
        } else if let Some(row) = list.get_mut(gpu as usize) {
            row.values[k] = v;
        }
    }
    list.retain(|x| x.values[..8].iter().any(Option::is_some));
    (!list.is_empty()).then_some(list)
}
fn snapshot(handle: HANDLE, len: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0u8; len];
    // Map exactly the requested size; the system rejects a short section.
    // Copy before parsing so foreign counts are never used to index a live view.
    unsafe {
        let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, len);
        if view.Value.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), bytes.as_mut_ptr(), len);
        UnmapViewOfFile(view);
    }
    Some(bytes)
}
fn afterburner() -> Option<Vec<Reading>> {
    let h = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, windows_sys::w!("MAHMSharedMemory")) };
    if h.is_null() {
        return None;
    }
    let bytes = snapshot(h, 32).and_then(|header| snapshot(h, Layout::from(&header)?.size()));
    unsafe {
        CloseHandle(h);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    parse(&bytes?, now)
}
fn smi_row(line: &str) -> Option<Reading> {
    let parts: Vec<_> = line.split(',').map(str::trim).collect();
    if parts.len() != 8 || parts[0].is_empty() {
        return None;
    }
    let mut values = [None; METRICS];
    for (k, s) in [0, 1, 2, 3, 4, 5, 7].into_iter().zip(&parts[1..]) {
        values[k] = s.parse().ok().and_then(|v| acceptable(k, v));
    }
    Some(Reading {
        name: parts[0].to_owned(),
        source: "NVIDIA SMI",
        values,
    })
}
fn nvidia() -> Option<Vec<Reading>> {
    let path = system_file("nvidia-smi.exe")?;
    let out=std::process::Command::new(&path).current_dir(path.parent()?)
        .args(["--query-gpu=name,temperature.gpu,utilization.gpu,clocks.gr,clocks.mem,power.draw,fan.speed,memory.used","--format=csv,noheader,nounits"])
        .creation_flags(0x08000000).output().ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(smi_row)
            .collect()
    })
}
pub fn read() -> Vec<Reading> {
    let mut cards = afterburner().unwrap_or_else(|| {
        let mut rows = nvidia().unwrap_or_default();
        rows.extend(super::amd::readings());
        rows
    });
    // Some GeForce drivers expose sampled power even when SMI returns N/A.
    // A name alone is ambiguous when multiple identical GPUs are installed.
    if cards
        .iter()
        .any(|r| r.source == "NVIDIA SMI" && r.values[4].is_none())
        && let Ok(driver) = super::nvml::Driver::open()
        && let Ok(devices) = driver.cards()
    {
        for row in &mut cards {
            if row.source != "NVIDIA SMI" || row.values[4].is_some() {
                continue;
            }
            let mut matches = devices.iter().filter(|c| c.board.name == row.name);
            if let Some(card) = matches.next()
                && matches.next().is_none()
                && let Ok(watts) = card.draw(&mut 0)
            {
                row.values[4] = acceptable(4, watts as f32);
                row.source = "NVIDIA SMI + NVML";
            }
        }
    }
    for r in native(0x8086) {
        if !cards
            .iter()
            .any(|x| x.source != r.source && x.name.eq_ignore_ascii_case(&r.name))
        {
            cards.push(r)
        }
    }
    cards
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Raw {
    name: [u16; 128],
    vendor: u32,
    temp: u32,
    core: u32,
    memory: u32,
    rpm: u32,
}
unsafe extern "C" {
    fn tr_sensors(rows: *mut Raw, capacity: u32, vendor: u32) -> u32;
}
fn native(vendor: u32) -> Vec<Reading> {
    let mut rows = [Raw {
        name: [0; 128],
        vendor: 0,
        temp: 0,
        core: 0,
        memory: 0,
        rpm: 0,
    }; 16];
    let n = unsafe { tr_sensors(rows.as_mut_ptr(), rows.len() as u32, vendor) };
    rows.iter()
        .take(n as usize)
        .filter(|r| r.vendor == vendor)
        .map(convert)
        .collect()
}
fn convert(r: &Raw) -> Reading {
    let mut values = [None; METRICS];
    for (i, n, scale) in [
        (0, r.temp, 10.),
        (2, r.core, 1.),
        (3, r.memory, 1.),
        (6, r.rpm, 1.),
    ] {
        if n > 0 {
            values[i] = acceptable(i, n as f32 / scale)
        }
    }
    let end = r.name.iter().position(|&x| x == 0).unwrap_or(128);
    Reading {
        name: String::from_utf16_lossy(&r.name[..end]),
        source: "Windows WDDM",
        values,
    }
}
#[test]
fn intel_uma_and_discrete() {
    for (name, mem) in [("Intel UHD Graphics", 0), ("Intel Arc A770", 2000)] {
        let mut raw = Raw {
            name: [0; 128],
            vendor: 0x8086,
            temp: 485,
            core: 1500,
            memory: mem,
            rpm: 0,
        };
        for (a, b) in raw.name.iter_mut().zip(name.encode_utf16()) {
            *a = b
        }
        let r = convert(&raw);
        assert_eq!(r.name, name);
        assert_eq!(r.values[0], Some(48.5));
        assert_eq!(r.values[3], (mem > 0).then_some(mem as f32));
        assert_eq!(r.values[6], None);
    }
}
#[test]
#[ignore = "local DXGI adapter"]
fn wddm_local() {
    let rows = native(0x10de);
    assert!(!rows.is_empty());
    for r in rows {
        println!("{} {:?}", r.name, r.values);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_and_stale_snapshots() {
        let mut data = vec![0; 32 + 1324 + 1304];
        for (i, n) in [
            u32::from_be_bytes(*b"MAHM"),
            0x20000,
            32,
            1,
            1324,
            100,
            1,
            1304,
        ]
        .into_iter()
        .enumerate()
        {
            data[i * 4..i * 4 + 4].copy_from_slice(&n.to_le_bytes());
        }
        data[1332..1336].copy_from_slice(&54.5f32.to_le_bytes());
        assert_eq!(parse(&data, 100).unwrap()[0].values[0], Some(54.5));
        assert!(parse(&data, 120).is_none());
        assert!(parse(&data[..100], 100).is_none());
        data[1332..1336].copy_from_slice(&f32::MAX.to_le_bytes());
        assert!(parse(&data, 100).is_none());
        data[12..16].fill(255);
        assert!(Layout::from(&data).is_none());
    }
    #[test]
    fn missing_data_is_not_zero() {
        let row = smi_row("NVIDIA RTX, 53, 31, 2450, 8400, [N/A], 0, 3000").unwrap();
        assert_eq!(row.values[4], None);
        assert_eq!(row.values[5], Some(0.));
        assert_eq!(row.values[7], Some(3000.));
    }
    #[test]
    #[ignore = "Read local MSI and NVIDIA sensors only"]
    fn live_sources() {
        for rows in [afterburner(), nvidia()] {
            let rows = rows.expect("provider absent");
            assert!(!rows.is_empty());
            for r in rows {
                println!("{} {} {:?}", r.source, r.name, r.values);
                assert!(r.values[0].is_some());
            }
        }
    }
}

#[test]
#[ignore = "Requires local GeForce telemetry"]
fn local_sampled_power() {
    let cards = read();
    let r = cards.iter().find(|r| r.name.contains("GeForce")).unwrap();
    println!("{} {} {:?}", r.source, r.name, r.values[4]);
    assert!(r.values[4].is_some_and(|w| w > 0.));
}
