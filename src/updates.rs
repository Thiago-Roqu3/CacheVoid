use sha2::{Digest, Sha256};
use std::{
    ffi::c_void,
    io::{self, Error},
    ptr::{null, null_mut},
    thread,
};
use windows_sys::Win32::Networking::WinHttp::*;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn handle(p: *mut c_void) -> io::Result<Handle> {
    if p.is_null() {
        Err(Error::last_os_error())
    } else {
        Ok(Handle(p))
    }
}
fn get(host: &str, path: &str, limit: usize) -> io::Result<Vec<u8>> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    // WinHTTP keeps default certificate verification. All calls are synchronous.
    unsafe {
        let session = handle(WinHttpOpen(
            windows_sys::w!("CacheVoid"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10000, 10000, 10000, 20000);
        let conn = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let req = handle(WinHttpOpenRequest(
            conn.0,
            windows_sys::w!("GET"),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(Error::last_os_error());
        }
        let mut status = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            std::ptr::from_mut(&mut status).cast(),
            &mut size,
            null_mut(),
        ) == 0
            || status != 200
        {
            return Err(Error::other(format!("GitHub HTTP {status}")));
        }
        let mut bytes = Vec::new();
        let mut buffer = vec![0u8; 65536];
        loop {
            let mut n = 0;
            if WinHttpReadData(
                req.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut n,
            ) == 0
            {
                return Err(Error::last_os_error());
            }
            if n == 0 {
                break;
            }
            if bytes.len() + n as usize > limit {
                return Err(Error::other("Arquivo maior que o limite"));
            }
            bytes.extend(&buffer[..n as usize]);
        }
        Ok(bytes)
    }
}
fn version(tag: &str) -> Option<[u32; 3]> {
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    if tag.len() > 32 || !tag.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let numbers = tag
        .split('.')
        .map(|s| s.parse::<u32>())
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    numbers.try_into().ok()
}
fn update() -> io::Result<String> {
    let Some(repo) = option_env!("CACHEVOID_RELEASE_REPO") else {
        return Ok("Atualizações disponíveis após a publicação oficial.".into());
    };
    let data = get(
        "api.github.com",
        &format!("/repos/{repo}/releases/latest"),
        1024 * 1024,
    )?;
    let release: serde_json::Value = serde_json::from_slice(&data)?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or_else(|| Error::other("Versão ausente"))?;
    let latest = version(tag).ok_or_else(|| Error::other("Versão inválida"))?;
    if Some(latest) <= version(env!("CARGO_PKG_VERSION")) {
        return Ok("Versão atualizada".into());
    }
    let asset = release["assets"]
        .as_array()
        .and_then(|list| list.iter().find(|a| a["name"] == "CacheVoid.exe"))
        .ok_or_else(|| Error::other("Executável ausente"))?;
    let digest = asset["digest"]
        .as_str()
        .ok_or_else(|| Error::other("SHA-256 ausente"))?;
    let bytes = get(
        "github.com",
        &format!("/{repo}/releases/download/{tag}/CacheVoid.exe"),
        32 * 1024 * 1024,
    )?;
    if !bytes.starts_with(b"MZ") || format!("sha256:{:x}", Sha256::digest(&bytes)) != digest {
        return Err(Error::other("Falha na verificação do arquivo"));
    }
    let dest = crate::library::data(&format!("CacheVoid-{tag}.exe"))?;
    stage(&dest, &bytes)?;
    Ok(format!("Atualização verificada em {}", dest.display()))
}
fn stage(dest: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let tmp = dest.with_extension(format!("{}.part", std::process::id()));
    let mut file = std::fs::File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, dest)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
#[derive(Default)]
pub struct Updater {
    job: Option<thread::JoinHandle<io::Result<String>>>,
    pub note: String,
}
impl Updater {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn check(&mut self) {
        if !self.busy() {
            self.note = "Verificando…".into();
            self.job = Some(thread::spawn(update))
        }
    }
    pub fn poll(&mut self) {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.note = self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(Error::other("Erro")))
                .unwrap_or_else(|e| e.to_string());
        }
    }
}
#[test]
fn releases() {
    assert!(version("v1.12.1") > version("1.2.3"));
    for tag in [
        "../test",
        "vv1.2.3",
        "v1.2.3/../",
        "v1.2",
        "v1.2.3-rc1",
        "v+1.2.3",
    ] {
        assert_eq!(version(tag), None);
    }
}
#[test]
fn stage_replaces_only_completed_downloads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("download");
    stage(&path, b"old").unwrap();
    let partial = path.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&partial, b"busy").unwrap();
    assert!(stage(&path, b"new").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old");
    std::fs::remove_file(partial).unwrap();
    stage(&path, b"new").unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b"new");
}
