use std::{os::windows::ffi::OsStrExt, path::Path, ptr::null};
use windows_sys::Win32::System::RestartManager::*;

struct Session(u32);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            RmEndSession(self.0);
        }
    }
}

// Restart Manager is queried only on sharing violations. Never close other apps.
fn owners(path: &Path) -> Vec<String> {
    let mut id = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    let filename: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // The buffers and the session stay alive through every synchronous call.
    unsafe {
        if RmStartSession(&mut id, 0, key.as_mut_ptr()) != 0 {
            return vec![];
        }
        let session = Session(id);
        if RmRegisterResources(session.0, 1, &filename.as_ptr(), 0, null(), 0, null()) != 0 {
            return vec![];
        }
        let mut list = vec![RM_PROCESS_INFO::default(); 64];
        let (mut needed, mut len, mut reasons) = (0, list.len() as u32, 0);
        if RmGetList(
            session.0,
            &mut needed,
            &mut len,
            list.as_mut_ptr(),
            &mut reasons,
        ) != 0
        {
            return vec![];
        }
        list.iter()
            .take(len as usize)
            .map(|p| {
                let name = String::from_utf16_lossy(
                    p.strAppName.split(|&x| x == 0).next().unwrap_or_default(),
                );
                format!("{name} (PID {})", p.Process.dwProcessId)
            })
            .collect()
    }
}
pub fn describe(path: &Path, err: std::io::Error) -> std::io::Error {
    if matches!(err.raw_os_error(), Some(32 | 33)) {
        let names = owners(path);
        if !names.is_empty() {
            return std::io::Error::other(format!(
                "{} — em uso por {}",
                path.display(),
                names.join(", ")
            ));
        }
    }
    std::io::Error::other(format!("{} — {err}", path.display()))
}
