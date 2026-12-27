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
        let mut high: Option<f64> = None;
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
            if name.contains("_Total") || (index == 1 && !name.ends_with("engtype_3D")) {
                continue;
            }
            let v = if index == 2 { 100. - value } else { value };
            high = Some(high.unwrap_or(0.).max(v.clamp(0., 100.)));
        }
        high
    }
}
