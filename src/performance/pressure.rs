//! PDH samples are optional. A missing provider must never be displayed as 0% load.
use std::ptr::null_mut;
use windows_sys::Win32::System::Performance::*;
pub(super) struct Counters {
    query: PDH_HQUERY,
    handles: [PDH_HCOUNTER; 3],
    sum: [f64; 3],
    reads: [u32; 3],
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl Counters {
    pub(super) fn open() -> Option<Self> {
        Self::with_counters(false)
    }
    pub(super) fn gpu_only() -> Option<Self> {
        Self::with_counters(true)
    }
    fn with_counters(gpu_only: bool) -> Option<Self> {
        let mut query = null_mut();
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut sample = Self {
            query,
            handles: [null_mut(); 3],
            sum: [0.; 3],
            reads: [0; 3],
        };
        for (index, (handle, path)) in sample
            .handles
            .iter_mut()
            .zip([
                windows_sys::w!("\\Processor Information(*)\\% Processor Time"),
                windows_sys::w!("\\GPU Engine(*)\\Utilization Percentage"),
                windows_sys::w!("\\PhysicalDisk(*)\\% Idle Time"),
            ])
            .enumerate()
        {
            if gpu_only && index != 1 {
                continue;
            }
            if unsafe { PdhAddEnglishCounterW(query, path, 0, handle) } != 0 {
                *handle = null_mut();
            }
        }
        (unsafe { PdhCollectQueryData(query) } == 0).then_some(sample)
    }
    pub(super) fn sample_gpu(&mut self) -> Option<f32> {
        let h = self.handles[1];
        if h.is_null() || unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        max_value(h, 1).map(|v| v as f32)
    }
    pub(super) fn sample(&mut self) {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return;
        }
        for (i, &h) in self.handles.iter().enumerate() {
            if !h.is_null()
                && let Some(v) = max_value(h, i)
            {
                self.sum[i] += v;
                self.reads[i] += 1;
            }
        }
    }
    pub(super) fn means(&self) -> [Option<f32>; 3] {
        std::array::from_fn(|i| {
            (self.reads[i] > 0).then(|| (self.sum[i] / self.reads[i] as f64) as f32)
        })
    }
}

fn max_value(handle: PDH_HCOUNTER, index: usize) -> Option<f64> {
    let mut high: Option<f64> = None;
    visit(handle, |name, value| {
        if name.contains("_Total") || (index == 1 && !is_3d(name)) {
            return;
        }
        let v = if index == 2 { 100. - value } else { value };
        high = Some(high.unwrap_or(0.).max(v.clamp(0., 100.)));
    })?;
    high
}
fn visit(handle: PDH_HCOUNTER, mut f: impl FnMut(&str, f64)) -> Option<()> {
    let (mut bytes, mut count) = (0, 0);
    // PDH returns a contiguous array followed by NUL-terminated UTF-16 instance names.
    // Keep the backing storage aligned and validate each offset before reading it.
    unsafe {
        if PdhGetFormattedCounterArrayW(handle, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut())
            != PDH_MORE_DATA
            || bytes == 0
            || bytes > 8 * 1024 * 1024
        {
            return None;
        }
        let len = bytes as usize;
        let mut buf = vec![
            PDH_FMT_COUNTERVALUE_ITEM_W::default();
            len.div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
        ];
        if PdhGetFormattedCounterArrayW(
            handle,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            buf.as_mut_ptr(),
        ) != 0
        {
            return None;
        }
        let base = buf.as_ptr().cast::<u8>();
        for item in buf.get(..count as usize)? {
            if item.FmtValue.CStatus > 1 {
                continue;
            }
            let value = item.FmtValue.Anonymous.doubleValue;
            if !value.is_finite() {
                continue;
            }
            let offset = (item.szName as usize).checked_sub(base as usize)?;
            if offset % 2 != 0 || offset >= len {
                return None;
            }
            let raw =
                std::slice::from_raw_parts(base.add(offset).cast::<u16>(), (len - offset) / 2);
            let name = String::from_utf16_lossy(&raw[..raw.iter().position(|&c| c == 0)?]);
            f(&name, value);
        }
        Some(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Stream {
    pid: u32,
    luid: [u32; 2],
    phys: u32,
}
fn is_3d(name: &str) -> bool {
    name.rsplit_once('_').is_some_and(|(prefix, kind)| {
        prefix.ends_with("_engtype") && kind.eq_ignore_ascii_case("3D")
    })
}
fn stream(name: &str) -> Option<(Stream, &str)> {
    let (pid, rest) = name.strip_prefix("pid_")?.split_once("_luid_0x")?;
    let (high, rest) = rest.split_once("_0x")?;
    let (low, rest) = rest.split_once("_phys_")?;
    let (phys, suffix) = rest.split_once('_').unwrap_or((rest, ""));
    let luid = [
        u32::from_str_radix(low, 16).ok()?,
        u32::from_str_radix(high, 16).ok()?,
    ];
    let pid = pid.parse().ok()?;
    if pid == 0 || luid == [0, 0] {
        return None;
    }
    Some((
        Stream {
            pid,
            luid,
            phys: phys.parse().ok()?,
        },
        suffix,
    ))
}
pub(super) struct Usage {
    pub pid: u32,
    pub gpu: String,
    pub busy: f64,
    pub shared: Option<u64>,
    pub dedicated: Option<u64>,
}
/// Match at the adapter and physical-node level. Never add memory from
/// different processes or combine utilization from multiple 3D engines.
pub(super) fn processes(cards: &[super::gpu::advanced::Device]) -> Option<Vec<Usage>> {
    let q = Counters::gpu_only()?;
    let engine = q.handles[1];
    if engine.is_null() {
        return None;
    }
    let handles = [
        windows_sys::w!("\\GPU Process Memory(*)\\Shared Usage"),
        windows_sys::w!("\\GPU Process Memory(*)\\Dedicated Usage"),
    ]
    .map(|path| {
        let mut h = null_mut();
        (unsafe { PdhAddEnglishCounterW(q.query, path, 0, &mut h) } == 0 && !h.is_null())
            .then_some(h)
    });
    std::thread::sleep(std::time::Duration::from_millis(500));
    if unsafe { PdhCollectQueryData(q.query) } != 0 {
        return None;
    }
    let mut usage = std::collections::BTreeMap::<Stream, f64>::new();
    visit(engine, |name, value| {
        if let Some((id, suffix)) = stream(name)
            && is_3d(suffix)
            && value > 0.
        {
            let v = usage.entry(id).or_default();
            *v = v.max(value.min(100.));
        }
    })?;
    let [shared, dedicated] = handles.map(|counter| {
        let mut bytes = std::collections::BTreeMap::new();
        visit(counter?, |name, value| {
            if let Some((id, "")) = stream(name)
                && value >= 0.
            {
                bytes.insert(id, value as u64);
            }
        })?;
        Some(bytes)
    });
    let mut result = usage
        .into_iter()
        .filter_map(|(id, busy)| {
            let card = cards.iter().find(|c| c.luid == id.luid)?;
            Some(Usage {
                pid: id.pid,
                gpu: card.label.clone(),
                busy,
                shared: shared.as_ref().and_then(|m| m.get(&id).copied()),
                dedicated: dedicated.as_ref().and_then(|m| m.get(&id).copied()),
            })
        })
        .collect::<Vec<_>>();
    result.sort_by(|a, b| b.busy.total_cmp(&a.busy));
    result.truncate(5);
    Some(result)
}

pub(super) fn show(ui: &mut crate::egui::Ui, usage: Option<&[Usage]>) {
    use crate::{amount, localized as tr};
    ui.strong(tr!(
        "Processos 3D • amostra",
        "3D processes • sample",
        "Procesos 3D • muestra"
    ));
    match usage {
        None => {
            ui.weak(tr!(
                "Contadores indisponíveis.",
                "Counters unavailable.",
                "Contadores no disponibles."
            ));
        }
        Some([]) => {
            ui.weak(tr!(
                "Sem atividade 3D identificada.",
                "No 3D activity identified.",
                "Sin actividad 3D identificada."
            ));
        }
        Some(rows) => {
            for r in rows {
                let shared = r.shared.map_or_else(|| "—".into(), amount);
                let dedicated = r.dedicated.map_or_else(|| "—".into(), amount);
                ui.label(tr!(
                        "PID {}   ·   {}   ·   {:.1}%   ·   dedicada {dedicated}   ·   compartilhada {shared}",
                        "PID {}   ·   {}   ·   {:.1}%   ·   dedicated {dedicated}   ·   shared {shared}",
                        "PID {}   ·   {}   ·   {:.1}%   ·   dedicada {dedicated}   ·   compartida {shared}",
                        r.pid,
                        r.gpu,
                        r.busy
                    ));
            }
        }
    }
    ui.weak(tr!("Atualize com o jogo aberto. Compare o PID com o Gerenciador de Tarefas e o p99 em Quadros.","Refresh with the game open. Match the PID in Task Manager and compare p99 in Frames.","Actualiza con el juego abierto. Comprueba el PID en el Administrador de tareas y el p99 en Cuadros."));
}

#[test]
fn pdh_matches_only_same_adapter_pid_and_physical_node() {
    assert!(is_3d("eng_0_engtype_3D") && is_3d("eng_0_engtype_3d"));
    assert!(!is_3d("eng_0_engtype_Copy"));
    let key = "pid_210_luid_0x0000000a_0x0003a321_phys_0";
    let (id, "") = stream(key).unwrap() else {
        panic!()
    };
    assert_eq!(id.luid, [0x3a321, 10]);
    assert_eq!(stream(&format!("{key}_eng_0_engtype_3D")).unwrap().0, id);
    for other in ["210_", "0000000a", "0003a321", "phys_0"] {
        assert_ne!(
            stream(&key.replace(other, &format!("{other}1"))).map(|x| x.0),
            Some(id)
        );
    }
    assert!(stream("pid_32_luid_bad").is_none());
}
