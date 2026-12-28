//! DPAPI, current user only. The purpose is public context, not a secret.
//! Never reuse a protected buffer as a different file or an elevation request.
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB as Blob, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zeroize::{Zeroize, Zeroizing};

pub(crate) const OVERHEAD: usize = 16 * 1024;
fn blob(bytes: &[u8]) -> io::Result<Blob> {
    Ok(Blob {
        cbData: bytes
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

struct Allocation(Blob);
impl Drop for Allocation {
    fn drop(&mut self) {
        if !self.0.pbData.is_null() {
            // DPAPI owns this allocation until it transfers it on success.
            unsafe {
                std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize).zeroize();
                LocalFree(self.0.pbData.cast());
            }
        }
    }
}

fn transform(
    bytes: &[u8],
    purpose: &[u8],
    limit: usize,
    encrypt: bool,
) -> io::Result<Zeroizing<Vec<u8>>> {
    if bytes.is_empty() || purpose.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let input = blob(bytes)?;
    let context = blob(purpose)?;
    let mut result = Blob::default();
    // The input and entropy slices remain alive throughout these synchronous calls.
    // No machine-wide key, UI prompt or plaintext fallback.
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                null(),
                &context,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut result,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                &context,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut result,
            )
        }
    };
    if ok == 0 {
        // Never surface a missing key as a missing backup.
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Proteção de dados do Windows · {}",
                io::Error::last_os_error()
            ),
        ));
    }
    let data = Allocation(result);
    if data.0.pbData.is_null() || data.0.cbData == 0 || data.0.cbData as usize > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let output = unsafe { std::slice::from_raw_parts(data.0.pbData, data.0.cbData as usize) };
    Ok(Zeroizing::new(output.to_vec()))
}

pub(crate) fn seal(bytes: &[u8], purpose: &[u8]) -> io::Result<Zeroizing<Vec<u8>>> {
    transform(bytes, purpose, bytes.len().saturating_add(OVERHEAD), true)
}
pub(crate) fn open(bytes: &[u8], purpose: &[u8], limit: usize) -> io::Result<Zeroizing<Vec<u8>>> {
    if bytes.len() > limit.saturating_add(OVERHEAD) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    transform(bytes, purpose, limit, false)
}

#[test]
fn scope_and_length_are_enforced() {
    let plain = b"temporary test data";
    let wrapped = seal(plain, b"test/a").unwrap();
    assert_eq!(&**open(&wrapped, b"test/a", plain.len()).unwrap(), plain);
    assert!(open(&wrapped, b"test/b", plain.len()).is_err());
    assert!(open(&wrapped, b"test/a", plain.len() - 1).is_err());
    assert!(open(&[], b"test/a", plain.len()).is_err());
}
