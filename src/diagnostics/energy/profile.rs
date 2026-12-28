//! Processor settings of Dynamic Boost Performance. Copy the destination PC's
//! other settings, including sleep buttons, screen timeouts and disk policy.
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{Foundation::LocalFree, System::Power::*},
    core::GUID,
};

mod ac;
pub(crate) mod adaptive;
pub(crate) use ac::AcSetting;

const PROCESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
const MAXIMUM: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);
const MINIMUM: GUID = GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964c);
const CLASS1_MAXIMUM: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ed);
const PARKING_MIN: GUID = GUID::from_u128(0x0cc5b647_c1df_4637_891a_dec35c318583);
const CLASS1_PARKING_MIN: GUID = GUID::from_u128(0x0cc5b647_c1df_4637_891a_dec35c318584);
const BOOST_POLICY: GUID = GUID::from_u128(0x45bcc044_d885_43e2_8605_ee0ec6e96b59);

const PARKING_MAX: GUID = GUID::from_u128(0xea062031_0e34_4ff1_9b6d_eb1059334028);
const CLASS1_PARKING_MAX: GUID = GUID::from_u128(0xea062031_0e34_4ff1_9b6d_eb1059334029);
const CLASS1_MINIMUM: GUID = GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964d);
const CLASS2_MINIMUM: GUID = GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964e);
const CLASS2_MAXIMUM: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ee);
const BOOST_MODE: GUID = GUID::from_u128(0xbe337238_0d82_4146_a960_4f3749d470c7);
const ENERGY_PREFERENCE: GUID = GUID::from_u128(0x36687f9e_e3a5_4dbf_b1dc_15eb381c6863);
const CLASS1_PREFERENCE: GUID = GUID::from_u128(0x36687f9e_e3a5_4dbf_b1dc_15eb381c6864);
const CLASS2_PREFERENCE: GUID = GUID::from_u128(0x36687f9e_e3a5_4dbf_b1dc_15eb381c6865);
const FREQUENCY_CAP: GUID = GUID::from_u128(0x75b0ae3f_bce0_45a7_8c89_c9611c25e100);
const CLASS1_FREQUENCY_CAP: GUID = GUID::from_u128(0x75b0ae3f_bce0_45a7_8c89_c9611c25e101);
const CLASS2_FREQUENCY_CAP: GUID = GUID::from_u128(0x75b0ae3f_bce0_45a7_8c89_c9611c25e102);

fn check(status: u32) -> io::Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

fn allocated_guid(get: impl FnOnce(*mut *mut GUID) -> u32) -> io::Result<GUID> {
    let mut ptr = null_mut();
    check(get(&mut ptr))?;
    if ptr.is_null() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Both PowrProf functions allocate a GUID with LocalAlloc on success.
    unsafe {
        let id = *ptr;
        LocalFree(ptr.cast());
        Ok(id)
    }
}

fn id_text(g: &GUID) -> String {
    let tail = u64::from_be_bytes(g.data4);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        g.data1,
        g.data2,
        g.data3,
        tail >> 48,
        tail & 0xffff_ffff_ffff
    )
}

// Each row applies to AC and battery. Class-specific settings are present
// only on some Windows versions. Missing base CPU and parking controls are fatal.
const SETTINGS: &[(GUID, u32, bool)] = &[
    (MAXIMUM, 100, true),
    (MINIMUM, 100, true),
    (PARKING_MAX, 100, true),
    (PARKING_MIN, 100, true),
    (CLASS1_PARKING_MAX, 100, false),
    (CLASS1_PARKING_MIN, 100, false),
    (CLASS1_MAXIMUM, 100, false),
    (CLASS1_MINIMUM, 100, false),
    (CLASS2_MAXIMUM, 100, false),
    (CLASS2_MINIMUM, 100, false),
    (BOOST_POLICY, 100, false),
    (BOOST_MODE, 2, false),
    (ENERGY_PREFERENCE, 0, false),
    (CLASS1_PREFERENCE, 0, false),
    (CLASS2_PREFERENCE, 0, false),
    (FREQUENCY_CAP, 0, false),
    (CLASS1_FREQUENCY_CAP, 0, false),
    (CLASS2_FREQUENCY_CAP, 0, false),
];

fn settings_match(scheme: &GUID, apply: bool) -> io::Result<bool> {
    for &(key, target, required) in SETTINGS {
        for ac in [true, false] {
            let read = if ac {
                PowerReadACValueIndex
            } else {
                PowerReadDCValueIndex
            };
            let write = if ac {
                PowerWriteACValueIndex
            } else {
                PowerWriteDCValueIndex
            };
            let mut value = 0;
            // All pointers refer to stack values valid for the synchronous API calls.
            let status = unsafe { read(null_mut(), scheme, &PROCESSOR, &key, &mut value) };
            if !required && matches!(status, 2 | 50 | 1168) {
                continue;
            }
            check(status)?;
            if value == target {
                continue;
            }
            if !apply {
                return Ok(false);
            }
            unsafe {
                check(write(null_mut(), scheme, &PROCESSOR, &key, target))?;
                check(read(null_mut(), scheme, &PROCESSOR, &key, &mut value))?;
            }
            if value != target {
                return Err(io::Error::other(format!(
                    "{} • {value} ≠ {target}",
                    id_text(&key)
                )));
            }
        }
    }
    Ok(true)
}

pub(super) fn active_id() -> io::Result<String> {
    allocated_guid(|out| unsafe { PowerGetActiveScheme(null_mut(), out) }).map(|id| id_text(&id))
}

pub(crate) fn cpu_values() -> io::Result<[[Option<u32>; 5]; 2]> {
    let id = allocated_guid(|out| unsafe { PowerGetActiveScheme(null_mut(), out) })?;
    let mut rows = [[None; 5]; 2];
    for (i, row) in rows.iter_mut().enumerate() {
        let read = if i == 0 {
            PowerReadACValueIndex
        } else {
            PowerReadDCValueIndex
        };
        for (slot, key) in
            row.iter_mut()
                .zip([MINIMUM, MAXIMUM, PARKING_MIN, BOOST_MODE, ENERGY_PREFERENCE])
        {
            let mut value = 0;
            if unsafe { read(null_mut(), &id, &PROCESSOR, &key, &mut value) } == 0 {
                *slot = Some(value);
            }
        }
    }
    Ok(rows)
}
pub(super) fn configured(id: &str) -> io::Result<bool> {
    let value = u128::from_str_radix(&id.replace('-', ""), 16).map_err(io::Error::other)?;
    settings_match(&GUID::from_u128(value), false)
}

pub(super) fn parking_limit() -> io::Result<u32> {
    let mut max = 0;
    check(unsafe { PowerReadValueMax(null_mut(), &PROCESSOR, &PARKING_MIN, &mut max) })?;
    Ok(max)
}

// The range belongs to Windows, not to a single scheme. Change only the
// known 0..0 restriction, after review. Recheck before applying or undoing.
pub(super) fn change_limit(expected: u32, new: u32) -> io::Result<()> {
    if parking_limit()? != expected {
        return Err(io::Error::other("CPMinCores • configuração alterada"));
    }
    check(unsafe { PowerWriteValueMax(null_mut(), &PROCESSOR, &PARKING_MIN, new) })?;
    if parking_limit()? != new {
        return Err(io::Error::other("CPMinCores • falha na verificação"));
    }
    Ok(())
}

/// A processor can be idle and still unparked. Sample the actual Windows
/// CPU-set flags rather than inferring parking from usage or the plan name.
pub(crate) fn parking() -> io::Result<(u32, u32, usize, usize)> {
    topology().map(|s| (s.parked, s.total, s.fast, s.efficient))
}

pub(crate) struct Topology {
    pub parked: u32,
    pub total: u32,
    pub fast: usize,
    pub efficient: usize,
    pub caches: usize,
    pub cores: usize,
}

pub(crate) fn topology() -> io::Result<Topology> {
    use windows_sys::Win32::System::SystemInformation::{
        CpuSetInformation, GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION as Record,
    };
    let mut len = 0;
    unsafe {
        GetSystemCpuSetInformation(null_mut(), 0, &mut len, null_mut(), 0);
    }
    if len == 0 || len > 16 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut buffer = vec![Record::default(); (len as usize).div_ceil(size_of::<Record>())];
    if unsafe { GetSystemCpuSetInformation(buffer.as_mut_ptr(), len, &mut len, null_mut(), 0) } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut offset = 0;
    let mut total = 0;
    let mut parked = 0;
    let mut caches = std::collections::BTreeSet::new();
    let mut classes =
        std::collections::BTreeMap::<u8, std::collections::BTreeSet<(u16, u8)>>::new();
    while offset < len as usize {
        if len as usize - offset < size_of::<Record>() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // Records are variable-sized. Read only the fixed prefix after the bounds check.
        let record = unsafe { buffer.as_ptr().byte_add(offset).read_unaligned() };
        let size = record.Size as usize;
        if size < size_of::<Record>() || size > len as usize - offset {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if record.Type == CpuSetInformation {
            let set = unsafe { record.Anonymous.CpuSet };
            caches.insert((set.Group, set.LastLevelCacheIndex));
            classes
                .entry(set.EfficiencyClass)
                .or_default()
                .insert((set.Group, set.CoreIndex));
            total += 1;
            parked += u32::from(unsafe { record.Anonymous.CpuSet.Anonymous1.AllFlags } & 1);
        }
        offset += size;
    }
    if total == 0 {
        return Err(io::ErrorKind::NotFound.into());
    }
    let (fast, efficient) = if classes.len() == 2 {
        (
            classes.last_key_value().unwrap().1.len(),
            classes.first_key_value().unwrap().1.len(),
        )
    } else {
        (0, 0)
    };
    Ok(Topology {
        parked,
        total,
        fast,
        efficient,
        caches: caches.len(),
        cores: classes.values().map(|c| c.len()).sum(),
    })
}

// Remove only this newly created, inactive scheme if setup or validation fails.
pub(super) struct Draft(GUID);
impl Drop for Draft {
    fn drop(&mut self) {
        unsafe {
            PowerDeleteScheme(null_mut(), &self.0);
        }
    }
}
impl Draft {
    pub fn id(&self) -> String {
        id_text(&self.0)
    }
    pub fn keep(self) {
        std::mem::forget(self);
    }
}

pub(super) fn create(previous: &str, name: &str) -> io::Result<Draft> {
    let current = allocated_guid(|out| unsafe { PowerGetActiveScheme(null_mut(), out) })?;
    if id_text(&current) != previous {
        return Err(io::Error::other("Plano alterado externamente"));
    }
    let draft = Draft(allocated_guid(|out| unsafe {
        PowerDuplicateScheme(null_mut(), &current, out)
    })?);
    settings_match(&draft.0, true)?;
    let title: Vec<_> = name.encode_utf16().chain([0]).collect();
    let desc: Vec<_> = "TR Tweaks · Dynamic Boost Performance"
        .encode_utf16()
        .chain([0])
        .collect();
    unsafe {
        check(PowerWriteDescription(
            null_mut(),
            &draft.0,
            null(),
            null(),
            desc.as_ptr().cast(),
            (desc.len() * 2) as u32,
        ))?;
        check(PowerWriteFriendlyName(
            null_mut(),
            &draft.0,
            null(),
            null(),
            title.as_ptr().cast(),
            (title.len() * 2) as u32,
        ))?;
    }
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_processors_have_a_valid_parking_count() {
        let (parked, total, ..) = parking().unwrap();
        assert!(total > 0 && parked <= total);
    }
    #[test]
    fn guid_format_matches_powercfg() {
        assert_eq!(id_text(&PROCESSOR), "54533251-82be-4824-96c1-47b60b740d00");
    }
    #[test]
    #[ignore = "Creates and removes an inactive temporary power plan only with explicit opt-in"]
    fn temporary_profile_roundtrip() {
        if std::env::var_os("TRTWEAKS_TEST_POWER_PLAN").is_none() {
            return;
        }
        let before = super::super::plans().unwrap();
        let draft = create(&before.current, "TR Tweaks temporary test").unwrap();
        assert!(configured(&draft.id()).unwrap());
        let after = super::super::plans().unwrap();
        assert_eq!(after.current, before.current);
        assert_eq!(after.name(&draft.id()), "TR Tweaks temporary test");
        drop(draft);
        assert!(super::super::plans().unwrap() == before);
    }
}
