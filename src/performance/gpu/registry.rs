//! Typed, checked registry access shared by the GPU backup stores.
use crate::localized as tr;
use serde::{Deserialize, Serialize};
use std::{
    io::{Error, ErrorKind, Result},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Value {
    pub(super) kind: u32,
    pub(super) data: Vec<u8>,
}
pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(super) fn check(code: u32) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(Error::from_raw_os_error(code as i32))
    }
}
pub(super) struct Key(pub(super) HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
impl Key {
    pub(super) fn open(root: HKEY, path: &str, access: u32) -> Result<Self> {
        let mut key = null_mut();
        check(unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, access, &mut key) })?;
        Ok(Self(key))
    }
    pub(super) fn create(root: HKEY, path: &str, options: u32) -> Result<Self> {
        let mut key = null_mut();
        check(unsafe {
            RegCreateKeyExW(
                root,
                wide(path).as_ptr(),
                0,
                null(),
                options,
                KEY_READ | KEY_WRITE,
                null(),
                &mut key,
                null_mut(),
            )
        })?;
        Ok(Self(key))
    }
    pub(super) fn get(&self, name: &str) -> Result<Option<Value>> {
        let mut data = vec![0u8; 16384];
        let mut size = data.len() as u32;
        let mut kind = 0;
        let code = unsafe {
            RegQueryValueExW(
                self.0,
                wide(name).as_ptr(),
                null(),
                &mut kind,
                data.as_mut_ptr(),
                &mut size,
            )
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(code)?;
        data.truncate(size as usize);
        Ok(Some(Value { kind, data }))
    }
    pub(super) fn text(&self, name: &str) -> Result<String> {
        let v = self
            .get(name)?
            .filter(|v| v.kind == REG_SZ && v.data.len().is_multiple_of(2))
            .ok_or(ErrorKind::InvalidData)?;
        let units = v
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect::<Vec<_>>();
        let s = String::from_utf16(&units).map_err(Error::other)?;
        let s = s.trim_end_matches('\0');
        if s.is_empty() || s.len() > 256 || s.chars().any(char::is_control) {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(s.to_owned())
    }
    pub(super) fn replace(
        &self,
        name: &str,
        expected: Option<&Value>,
        desired: Option<&Value>,
    ) -> Result<()> {
        if self.get(name)?.as_ref() != expected {
            return Err(conflict());
        }
        if expected == desired {
            return Ok(());
        }
        let field = wide(name);
        check(unsafe {
            match desired {
                Some(v) => RegSetValueExW(
                    self.0,
                    field.as_ptr(),
                    0,
                    v.kind,
                    v.data.as_ptr(),
                    v.data.len() as u32,
                ),
                None => RegDeleteValueW(self.0, field.as_ptr()),
            }
        })?;
        if self.get(name)?.as_ref() != desired {
            return Err(conflict());
        }
        Ok(())
    }
}
pub(super) fn conflict() -> Error {
    Error::other(tr!(
        "GPU, driver ou valores alterados. Confira antes de repetir.",
        "GPU, driver or values changed. Review before retrying.",
        "GPU, controlador o valores modificados. Revisa antes de repetir."
    ))
}
