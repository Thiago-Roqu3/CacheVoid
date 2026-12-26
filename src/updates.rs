use std::{
    ffi::c_void,
    io::{self, Error},
    path::Path,
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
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
        if WinHttpSetTimeouts(session.0, 10000, 10000, 10000, 20000) == 0 {
            return Err(Error::last_os_error());
        }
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
const MAX_EXE: usize = 32 * 1024 * 1024;
fn release_asset<'a>(
    release: &'a serde_json::Value,
    repo: &str,
    tag: &str,
) -> io::Result<(&'a str, usize)> {
    let invalid = || Error::other("Arquivo de atualização inválido");
    let mut matches = release["assets"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|a| a["name"] == "CacheVoid.exe");
    let asset = matches.next().ok_or_else(invalid)?;
    let url = format!("https://github.com/{repo}/releases/download/{tag}/CacheVoid.exe");
    let size = asset["size"].as_u64().ok_or_else(invalid)?;
    let digest = asset["digest"].as_str().ok_or_else(invalid)?;
    if matches.next().is_some()
        || asset["state"] != "uploaded"
        || asset["browser_download_url"] != url
        || !(1..=MAX_EXE as u64).contains(&size)
        || !digest
            .strip_prefix("sha256:")
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return Err(invalid());
    }
    Ok((digest, size as usize))
}
fn verify(bytes: &[u8], digest: &str) -> io::Result<()> {
    let offset = bytes
        .get(60..64)
        .map(|v| u32::from_le_bytes(v.try_into().unwrap()) as usize)
        .unwrap_or(0);
    let header = bytes.get(offset..).unwrap_or_default();
    if bytes.len() > MAX_EXE
        || !bytes.starts_with(b"MZ")
        || offset < 64
        || header.len() < 24 + 112
        || !header.starts_with(b"PE\0\0\x64\x86")
        || header[24..26] != [0x0b,0x02] // PE32+
        || u16::from_le_bytes([header[22],header[23]]) & 0x2002 != 0x0002 // executable, not DLL
        || format!("sha256:{}", crate::sha256_hex(bytes)) != digest
    {
        return Err(Error::other("Falha na verificação do arquivo"));
    }
    Ok(())
}
fn update(auto: bool, closing: &Mutex<bool>) -> io::Result<String> {
    let Some(repo) = option_env!("CACHEVOID_RELEASE_REPO") else {
        return Ok(crate::localized!(
            "Esta compilação não tem um repositório de atualizações.",
            "No update repository configured for this build.",
            "Esta compilación no tiene un repositorio de actualizaciones."
        ));
    };
    let data = get(
        "api.github.com",
        &format!("/repos/{repo}/releases/latest"),
        1024 * 1024,
    )?;
    let release: serde_json::Value = serde_json::from_slice(&data)?;
    if release["draft"] != false || release["prerelease"] != false {
        return Err(Error::other("Release inválida"));
    }
    let tag = release["tag_name"]
        .as_str()
        .ok_or_else(|| Error::other("Versão ausente"))?;
    let latest = version(tag).ok_or_else(|| Error::other("Versão inválida"))?;
    if Some(latest) <= version(env!("CARGO_PKG_VERSION")) {
        return Ok(crate::localized!(
            "Você já usa a versão mais recente.",
            "You're up to date.",
            "Ya tienes la última versión."
        ));
    }
    let (digest, size) = release_asset(&release, repo, tag)?;
    let exe = std::env::current_exe()?;
    let original = if auto
        && repo == "Thiago-Roqu3/CacheVoid"
        && unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() == 0 }
    {
        let current = crate::sha256_hex(&std::fs::read(&exe)?);
        if digest.strip_prefix("sha256:") == Some(current.as_str()) {
            return Ok(crate::localized!(
                "Reabra o CacheVoid para usar {tag}.",
                "Reopen CacheVoid to use {tag}.",
                "Vuelve a abrir CacheVoid para usar {tag}."
            ));
        }
        Some(current)
    } else {
        None
    };
    let bytes = get(
        "github.com",
        &format!("/{repo}/releases/download/{tag}/CacheVoid.exe"),
        size,
    )?;
    if bytes.len() != size {
        return Err(Error::other("Download incompleto"));
    }
    verify(&bytes, digest)?;
    let mut failure = None;
    if let Some(previous) = original {
        // Never install based on an unsaved toggle, or after another instance
        // has replaced this executable during the download.
        let saved = crate::library::load::<crate::library::Prefs>("settings.json")?;
        if saved.updates && saved.auto_install {
            let current = crate::sha256_hex(&std::fs::read(&exe)?);
            if current != previous {
                return Err(Error::other("O executável mudou. Reabra o CacheVoid."));
            }
            match install(&exe, &bytes, closing) {
                Ok(()) => {
                    return Ok(crate::localized!(
                        "{tag} instalada. Saia pela bandeja e reabra o CacheVoid.",
                        "{tag} installed. Exit from the tray and reopen CacheVoid.",
                        "{tag} instalada. Sal desde la bandeja y vuelve a abrir CacheVoid."
                    ));
                }
                Err(err) => failure = Some(err),
            }
        }
    }
    let dest = crate::library::data(&format!("CacheVoid-{tag}.exe"))?;
    stage(&dest, &bytes)?;
    let path = dest.display();
    let note = crate::localized!(
        "Instalação manual • {path}",
        "Manual installation • {path}",
        "Instalación manual • {path}"
    );
    Ok(match failure {
        Some(err) => format!("{err}\n{note}"),
        None => note,
    })
}
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    // MoveFileW refuses an existing destination, including an earlier backup.
    let (from, to) = (wide(from), wide(to));
    let mut delays = [20, 40, 80, 160, 320].into_iter();
    loop {
        if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(from.as_ptr(), to.as_ptr()) }
            != 0
        {
            return Ok(());
        }
        let error = Error::last_os_error();
        // An executable may still be opening. Never retry conflicts or denied access.
        if error.raw_os_error()
            != Some(windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION as i32)
        {
            return Err(error);
        }
        let Some(ms) = delays.next() else {
            return Err(error);
        };
        thread::sleep(std::time::Duration::from_millis(ms));
    }
}
fn swap(dest: &Path, tmp: &Path, backup: &Path) -> io::Result<()> {
    move_new(dest, backup)?;
    if let Err(error) = move_new(tmp, dest) {
        move_new(backup, dest).map_err(|rollback| {
            Error::other(format!("{rollback} • Backup: {}", backup.display()))
        })?;
        return Err(error);
    }
    Ok(())
}
fn install(dest: &Path, bytes: &[u8], closing: &Mutex<bool>) -> io::Result<()> {
    let backup = dest.with_extension(format!("v{}.bak", env!("CARGO_PKG_VERSION")));
    write_pending(dest, bytes, |tmp| {
        // Keep shutdown from interrupting the two same-directory renames.
        let guard = closing.lock().map_err(|_| Error::other("CacheVoid"))?;
        if *guard {
            return Err(Error::other("CacheVoid encerrado"));
        }
        swap(dest, tmp, &backup)
    })
}
fn stage(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    write_pending(dest, bytes, |tmp| std::fs::rename(tmp, dest))
}
fn write_pending(
    dest: &Path,
    bytes: &[u8],
    commit: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    let nonce = getrandom::u64().map_err(|_| Error::other("RNG"))?;
    let tmp = dest.with_extension(format!("{nonce:016x}.part"));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_DELETE)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        commit(&tmp)
    })();
    drop(file);
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
#[derive(Default)]
pub struct Updater {
    job: Option<thread::JoinHandle<io::Result<String>>>,
    pub note: String,
    closing: Arc<Mutex<bool>>,
}
impl Drop for Updater {
    fn drop(&mut self) {
        if let Ok(mut closing) = self.closing.lock() {
            *closing = true;
        }
    }
}
impl Updater {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn check(&mut self, auto: bool) {
        if !self.busy() {
            self.note = crate::localized!("Verificando…", "Checking…", "Verificando…");
            let closing = self.closing.clone();
            self.job = Some(thread::spawn(move || update(auto, &closing)))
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
fn update_preferences_are_opt_in() {
    let prefs: crate::library::Prefs = serde_json::from_str(r#"{"updates":true}"#).unwrap();
    assert!(prefs.updates && !prefs.auto_install);
}
#[test]
fn release_requires_one_complete_matching_asset() {
    use serde_json::json;
    let asset = json!({
        "name":"CacheVoid.exe", "state":"uploaded", "size": 1024,
        "browser_download_url":"https://github.com/a/b/releases/download/v2.2.0/CacheVoid.exe",
        "digest":format!("sha256:{}", "a".repeat(64))
    });
    let valid = json!({"assets":[asset]});
    let check = |release: &serde_json::Value| release_asset(release, "a/b", "v2.2.0").is_ok();
    assert!(check(&valid));
    assert!(!check(&json!({"assets":[asset,asset]})));
    assert!(release_asset(&valid, "a/b", "v2.2.1").is_err());
    for (key, value) in [
        ("size", json!(0)),
        ("size", json!(MAX_EXE + 1)),
        ("digest", json!("sha256:12")),
        ("state", json!("starter")),
        ("browser_download_url", json!(null)),
    ] {
        let mut bad = valid.clone();
        bad["assets"][0][key] = value;
        assert!(!check(&bad));
    }
}
#[test]
fn verifies_x64_and_digest() {
    let mut bytes = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let digest = format!("sha256:{}", crate::sha256_hex(&bytes));
    verify(&bytes, &digest).unwrap();
    assert!(verify(&bytes, "sha256:bad").is_err());
    assert!(verify(&bytes[..63], &digest).is_err());
    let offset = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    bytes[offset + 23] |= 0x20;
    assert!(verify(&bytes, &format!("sha256:{}", crate::sha256_hex(&bytes))).is_err());
    bytes[offset + 23] &= !0x20;
    bytes[60..64].fill(255);
    assert!(verify(&bytes, &format!("sha256:{}", crate::sha256_hex(&bytes))).is_err());
}
#[test]
fn replace_running_copy() {
    use std::process::{Command, Stdio};
    if std::env::var_os("CACHEVOID_TEST_UPDATE_CHILD").is_some() {
        use std::io::Read;
        let _ = std::io::stdin().read(&mut [0; 1]);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("CacheVoid teste.exe");
    let exe = std::env::current_exe().unwrap();
    std::fs::copy(&exe, &dest).unwrap();
    let mut child = Command::new(&dest)
        .args(["--exact", "updates::replace_running_copy"])
        .env("CACHEVOID_TEST_UPDATE_CHILD", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut next = std::fs::read(exe).unwrap();
    next.push(0);
    let result = install(&dest, &next, &Mutex::new(false));
    assert!(child.wait().unwrap().success());
    result.unwrap();
    assert_eq!(std::fs::read(dest).unwrap().len(), next.len());
}
#[test]
fn update_waits_for_a_temporary_file_lock() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("locked.exe");
    let dest = dir.path().join("previous.bak");
    std::fs::write(&source, b"original").unwrap();
    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&source)
        .unwrap();
    let release = thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(45));
        drop(file);
    });
    move_new(&source, &dest).unwrap();
    release.join().unwrap();
    assert_eq!(std::fs::read(dest).unwrap(), b"original");
}

#[test]
fn rollback_and_backup_collision() {
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("app.exe");
    let backup = dir.path().join("app.bak");
    let pending = dir.path().join("missing.part");
    std::fs::write(&dest, b"old").unwrap();
    assert!(swap(&dest, &pending, &backup).is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), b"old");
    std::fs::write(&backup, b"protected").unwrap();
    assert!(swap(&dest, &pending, &backup).is_err());
    assert_eq!(std::fs::read(&backup).unwrap(), b"protected");
    assert!(install(&dest, b"new", &Mutex::new(true)).is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), b"old");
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
    assert!(write_pending(&path, b"new", |_| Err(Error::other("cancel"))).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old");
    stage(&path, b"new").unwrap();
    assert_eq!(std::fs::read(partial).unwrap(), b"busy");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    assert_eq!(std::fs::read(path).unwrap(), b"new");
}
