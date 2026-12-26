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

const PROCESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
const MAXIMUM: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);
const MINIMUM: GUID = GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964c);
const CLASS1_MAXIMUM: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ed);
const PARKING_MIN: GUID = GUID::from_u128(0x0cc5b647_c1df_4637_891a_dec35c318583);
const CLASS1_PARKING_MIN: GUID = GUID::from_u128(0x0cc5b647_c1df_4637_891a_dec35c318584);
const BOOST_POLICY: GUID = GUID::from_u128(0x45bcc044_d885_43e2_8605_ee0ec6e96b59);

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

fn set_percent(scheme: &GUID, key: &GUID, battery: bool, required: bool) -> io::Result<()> {
    let mut max = 0;
    // Some machines expose parking with a 0..0 range or have no second CPU class.
    let status = unsafe { PowerReadValueMax(null_mut(), &PROCESSOR, key, &mut max) };
    if !required && (status != 0 || max < 100) {
        return Ok(());
    }
    check(status)?;
    if max < 100 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut actual = 0;
    unsafe {
        check(PowerWriteACValueIndex(
            null_mut(),
            scheme,
            &PROCESSOR,
            key,
            100,
        ))?;
        check(PowerReadACValueIndex(
            null_mut(),
            scheme,
            &PROCESSOR,
            key,
            &mut actual,
        ))?;
        if actual != 100 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if battery {
            check(PowerWriteDCValueIndex(
                null_mut(),
                scheme,
                &PROCESSOR,
                key,
                100,
            ))?;
            check(PowerReadDCValueIndex(
                null_mut(),
                scheme,
                &PROCESSOR,
                key,
                &mut actual,
            ))?;
            if actual != 100 {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
    }
    Ok(())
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
    for key in [MAXIMUM, MINIMUM] {
        set_percent(&draft.0, &key, true, true)?;
    }
    for key in [CLASS1_MAXIMUM, PARKING_MIN, CLASS1_PARKING_MIN] {
        set_percent(&draft.0, &key, true, false)?;
    }
    set_percent(&draft.0, &BOOST_POLICY, false, false)?;
    let title: Vec<_> = name.encode_utf16().chain([0]).collect();
    let desc: Vec<_> = "CacheVoid · Dynamic Boost Performance"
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
    fn guid_format_matches_powercfg() {
        assert_eq!(id_text(&PROCESSOR), "54533251-82be-4824-96c1-47b60b740d00");
    }
    #[test]
    #[ignore = "Creates and removes an inactive temporary power plan only with explicit opt-in"]
    fn temporary_profile_roundtrip() {
        if std::env::var_os("CACHEVOID_TEST_POWER_PLAN").is_none() {
            return;
        }
        let before = super::super::plans().unwrap();
        let draft = create(&before.current, "CacheVoid temporary test").unwrap();
        let after = super::super::plans().unwrap();
        assert_eq!(after.current, before.current);
        assert_eq!(after.name(&draft.id()), "CacheVoid temporary test");
        drop(draft);
        assert!(super::super::plans().unwrap() == before);
    }
}
