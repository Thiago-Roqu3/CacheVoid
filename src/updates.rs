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
pub(crate) fn get(host: &str, path: &str, limit: usize) -> io::Result<Vec<u8>> {
    https(host, path, limit, None)
}
pub(crate) fn dns_query(host: &str, query: &[u8]) -> io::Result<Vec<u8>> {
    https(host, "/dns-query", 65535, Some(query))
}
fn https(host: &str, path: &str, limit: usize, body: Option<&[u8]>) -> io::Result<Vec<u8>> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    // WinHTTP keeps default certificate verification. All calls are synchronous.
    unsafe {
        let session = handle(WinHttpOpen(
            windows_sys::w!("TR Tweaks"),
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
            if body.is_some() {
                windows_sys::w!("POST")
            } else {
                windows_sys::w!("GET")
            },
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let (headers, len, ptr, size) = if let Some(bytes) = body {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            if WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                std::ptr::from_ref(&policy).cast(),
                4,
            ) == 0
            {
                return Err(Error::last_os_error());
            }
            (
                windows_sys::w!(
                    "Content-Type: application/dns-message\r\nAccept: application/dns-message\r\n"
                ),
                u32::MAX,
                bytes.as_ptr().cast(),
                bytes.len() as u32,
            )
        } else {
            (null(), 0, null(), 0)
        };
        if WinHttpSendRequest(req.0, headers, len, ptr, size, size, 0) == 0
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
            return Err(Error::other(format!("{host} HTTP {status}")));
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
pub(crate) const AUTOMATIC: bool = option_env!("TRTWEAKS_RELEASE_REPO").is_some()
    && option_env!("TRTWEAKS_SIGNER_SHA256").is_some();
const MAX_EXE: usize = 32 * 1024 * 1024;
const EXE: &str = "TRTweaks.exe";
const CHECKSUMS: &str = "SHA512.txt";
const SIGNATURE: &str = "SHA512.p7s";

fn trusted_pin(pins: &str, fingerprint: &str) -> bool {
    let valid = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
    valid(fingerprint)
        && pins
            .split(',')
            .any(|pin| valid(pin) && pin.eq_ignore_ascii_case(fingerprint))
}

// The detached CMS covers the precise release version and both artifact hashes.
// Trust comes from build-time pins, never from the release or the host environment.
fn authenticate(
    version: [u32; 3],
    manifest: &[u8],
    signature: &[u8],
    pins: &str,
) -> io::Result<()> {
    let denied = || Error::other("Atualização sem assinatura de confiança. Confira o publicador.");
    if pins.is_empty() || signature.is_empty() || signature.len() > 16384 {
        return Err(denied());
    }
    let [a, b, c] = version;
    let header = format!("TRTweaks Windows x64 {a}.{b}.{c}\n");
    let mut payload = header.into_bytes();
    payload.extend_from_slice(manifest);
    // Use stdin for the binary data to avoid shell parsing and environment size limits.
    use std::io::Write;
    use std::process::Stdio;
    let mut child = crate::shell::command(
        include_str!("verify-release.ps1"),
        &payload.len().to_string(),
    )?
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()?;
    let mut input = child.stdin.take().ok_or_else(denied)?;
    let sent = input
        .write_all(&payload)
        .and_then(|_| input.write_all(signature));
    drop(input);
    let output = child.wait_with_output()?;
    sent?;
    if !output.status.success()
        || !trusted_pin(pins, String::from_utf8_lossy(&output.stdout).trim())
    {
        return Err(denied());
    }
    Ok(())
}
#[test]
fn identity_is_pinned_and_rotatable() {
    let a = "ab".repeat(32);
    let b = "cd".repeat(32);
    assert!(trusted_pin(&format!("{a},{b}"), &b.to_uppercase()));
    assert!(!trusted_pin(&a, &b));
    assert!(!trusted_pin("", ""));
    assert!(!trusted_pin("bad", "bad"));
    assert!(authenticate([2, 5, 1], b"test", b"not a CMS", &a).is_err());
}
#[test]
fn signed_metadata_binds_version_and_hashes() {
    // Ephemeral test identity. Never installed or exported.
    let out=crate::shell::run(r#"
Add-Type -AssemblyName System.Security
$rsa=[Security.Cryptography.RSACng]::new(2048)
$r=[Security.Cryptography.X509Certificates.CertificateRequest]::new('CN=TR Test',$rsa,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
$c=$r.CreateSelfSigned([DateTimeOffset]::Now.AddDays(-1),[DateTimeOffset]::Now.AddDays(1))
$payload=[Text.Encoding]::ASCII.GetBytes('TRTweaks Windows x64 2.5.1'+[char]10+'manifest')
$cms=[Security.Cryptography.Pkcs.SignedCms]::new([Security.Cryptography.Pkcs.ContentInfo]::new($payload),$true)
$signer=[Security.Cryptography.Pkcs.CmsSigner]::new($c)
$signer.IncludeOption='EndCertOnly'
$signer.DigestAlgorithm=[Security.Cryptography.Oid]::new('2.16.840.1.101.3.4.2.1')
$cms.ComputeSignature($signer)
[Console]::Write([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($c.RawData)).Replace('-','')+':'+[BitConverter]::ToString($cms.Encode()))
"#).unwrap();
    let (pin, hex) = out.trim().split_once(':').unwrap();
    let signature = hex
        .split('-')
        .map(|v| u8::from_str_radix(v, 16).unwrap())
        .collect::<Vec<_>>();
    authenticate([2, 5, 1], b"manifest", &signature, pin).unwrap();
    assert!(authenticate([2, 5, 2], b"manifest", &signature, pin).is_err());
    assert!(authenticate([2, 5, 1], b"changed", &signature, pin).is_err());
    assert!(authenticate([2, 5, 1], b"manifest", &signature, &"00".repeat(32)).is_err());
}
const MAX_MANIFEST: usize = 4096;

fn download_asset(
    release: &serde_json::Value,
    repo: &str,
    tag: &str,
    name: &str,
) -> io::Result<Vec<u8>> {
    let (digest, size) = release_asset(release, repo, tag, name)?;
    let data = get(
        "github.com",
        &format!("/{repo}/releases/download/{tag}/{name}"),
        size,
    )?;
    if data.len() != size || format!("sha256:{}", crate::sha256_hex(&data)) != digest {
        return Err(Error::other("Download incompleto ou inválido"));
    }
    Ok(data)
}

fn executable_digest(manifest: &[u8]) -> io::Result<&str> {
    let invalid = || Error::other("SHA512.txt inválido ou ambíguo");
    if manifest.len() > MAX_MANIFEST || !manifest.is_ascii() {
        return Err(invalid());
    }
    let mut expected = None;
    let mut names = std::collections::HashSet::new();
    for line in std::str::from_utf8(manifest)
        .map_err(|_| invalid())?
        .lines()
    {
        let (hex, name) = line.split_once("  ").ok_or_else(invalid)?;
        if hex.len() != 128
            || !hex.bytes().all(|x| x.is_ascii_hexdigit())
            || name.is_empty()
            || !name
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
            || !names.insert(name.to_ascii_lowercase())
        {
            return Err(invalid());
        }
        if name == EXE {
            expected = Some(hex);
        }
    }
    expected.ok_or_else(invalid)
}

fn release_asset<'a>(
    release: &'a serde_json::Value,
    repo: &str,
    tag: &str,
    name: &str,
) -> io::Result<(&'a str, usize)> {
    let invalid = || Error::other("Arquivo de atualização inválido");
    let limit = match name {
        EXE => MAX_EXE,
        CHECKSUMS => MAX_MANIFEST,
        SIGNATURE => 16384,
        _ => return Err(invalid()),
    };
    let mut matches = release["assets"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|a| a["name"] == name);
    let asset = matches.next().ok_or_else(invalid)?;
    let url = format!("https://github.com/{repo}/releases/download/{tag}/{name}");
    let size = asset["size"].as_u64().ok_or_else(invalid)?;
    let digest = asset["digest"].as_str().ok_or_else(invalid)?;
    if matches.next().is_some()
        || asset["state"] != "uploaded"
        || asset["browser_download_url"] != url
        || !(1..=limit as u64).contains(&size)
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
        || !crate::sha512_hex(bytes).eq_ignore_ascii_case(digest)
    {
        return Err(Error::other("Falha na verificação do arquivo"));
    }
    Ok(())
}
fn update(closing: &Mutex<bool>) -> io::Result<String> {
    let Some(repo) = option_env!("TRTWEAKS_RELEASE_REPO") else {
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
    release_asset(&release, repo, tag, EXE)?;
    release_asset(&release, repo, tag, CHECKSUMS)?;
    let exe = std::env::current_exe()?;
    if repo != crate::RELEASE_REPO {
        return Err(Error::other("Repositório de atualização não autorizado"));
    }
    if unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 } {
        return Ok(crate::localized!(
            "Atualização pendente. A instalação será automática na próxima abertura sem privilégios de administrador.",
            "Update pending. Installation will run automatically on the next non-administrator launch.",
            "Actualización pendiente. Se instalará automáticamente al abrir sin privilegios de administrador."
        ));
    }
    let manifest = download_asset(&release, repo, tag, CHECKSUMS)?;
    let signature = download_asset(&release, repo, tag, SIGNATURE)?;
    authenticate(
        latest,
        &manifest,
        &signature,
        option_env!("TRTWEAKS_SIGNER_SHA256").unwrap_or(""),
    )?;
    let digest = executable_digest(&manifest)?;
    let current = crate::sha512_hex(&std::fs::read(&exe)?);
    if digest.eq_ignore_ascii_case(&current) {
        return Ok(crate::localized!(
            "Reabra o TR Tweaks para usar {tag}.",
            "Reopen TR Tweaks to use {tag}.",
            "Vuelve a abrir TR Tweaks para usar {tag}."
        ));
    }
    let bytes = download_asset(&release, repo, tag, EXE)?;
    verify(&bytes, digest)?;
    if crate::sha512_hex(&std::fs::read(&exe)?) != current {
        return Err(Error::other("O executável mudou durante a atualização."));
    }
    install(&exe, &bytes, closing)?;
    Ok(crate::localized!(
        "{tag} instalada. A nova versão será usada na próxima inicialização.",
        "{tag} installed. The new version will run on next launch.",
        "{tag} instalada. La nueva versión se usará en el próximo inicio."
    ))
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
        let guard = closing.lock().map_err(|_| Error::other("TR Tweaks"))?;
        if *guard {
            return Err(Error::other("TR Tweaks encerrado"));
        }
        swap(dest, tmp, &backup)
    })
}
#[cfg(test)]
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
    pub fn check(&mut self) {
        if AUTOMATIC && !self.busy() {
            self.note = crate::localized!("Verificando…", "Checking…", "Verificando…");
            let closing = self.closing.clone();
            self.job = Some(thread::spawn(move || update(&closing)))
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
fn legacy_settings_do_not_disable_updates() {
    let prefs: crate::library::Prefs =
        serde_json::from_str(r#"{"updates":false,"auto_install":false,"reduced_motion":true}"#)
            .unwrap();
    assert!(prefs.reduced_motion);
    let value = serde_json::to_value(prefs).unwrap();
    assert!(value.get("updates").is_none() && value.get("auto_install").is_none());
}
#[test]
fn release_requires_one_complete_matching_asset() {
    use serde_json::json;
    let asset = json!({
        "name":"TRTweaks.exe", "state":"uploaded", "size": 1024,
        "browser_download_url":"https://github.com/a/b/releases/download/v2.2.0/TRTweaks.exe",
        "digest":format!("sha256:{}", "a".repeat(64))
    });
    let valid = json!({"assets":[asset]});
    let check = |release: &serde_json::Value| release_asset(release, "a/b", "v2.2.0", EXE).is_ok();
    assert!(check(&valid));
    assert!(!check(&json!({"assets":[asset,asset]})));
    assert!(release_asset(&valid, "a/b", "v2.2.1", EXE).is_err());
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
fn requires_unambiguous_sha512_manifest() {
    let hex = crate::sha512_hex(b"test").to_uppercase();
    let row = format!("{hex}  TRTweaks.exe");
    assert_eq!(
        executable_digest(format!("{row}\r\n{hex}  TRTweaks-2.4.0-Windows-x64.zip\r\n").as_bytes())
            .unwrap(),
        hex
    );
    for bad in [
        format!("{row}\n{row}"),
        format!("{row}\n{hex}  trtweaks.exe"),
        format!("{hex}  other.exe"),
        format!("{row}\n{hex}  ../TRTweaks.exe"),
        format!("{}  TRTweaks.exe", "g".repeat(128)),
        format!("{}  TRTweaks.exe", "a".repeat(64)),
        " ".repeat(MAX_MANIFEST + 1),
    ] {
        assert!(executable_digest(bad.as_bytes()).is_err());
    }
}
#[test]
fn verifies_x64_and_digest() {
    let mut bytes = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    // Debug test binaries can exceed the installer limit. Check that they are
    // rejected even with a matching digest, then use a small real x64 PE.
    if cfg!(debug_assertions) && bytes.len() > MAX_EXE {
        assert!(verify(&bytes, &crate::sha512_hex(&bytes)).is_err());
        bytes = std::fs::read(crate::performance::system_file("where.exe").unwrap()).unwrap();
    }
    let digest = crate::sha512_hex(&bytes);
    verify(&bytes, &digest).unwrap();
    verify(&bytes, &digest.to_uppercase()).unwrap();
    assert!(verify(&bytes, &crate::sha512_hex(b"other")).is_err());
    assert!(verify(&bytes, "sha256:bad").is_err());
    assert!(verify(&bytes[..63], &digest).is_err());
    let offset = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    bytes[offset + 23] |= 0x20;
    assert!(verify(&bytes, &crate::sha512_hex(&bytes)).is_err());
    bytes[offset + 23] &= !0x20;
    bytes[60..64].fill(255);
    assert!(verify(&bytes, &crate::sha512_hex(&bytes)).is_err());
}
#[test]
fn replace_running_copy() {
    use std::process::{Command, Stdio};
    if std::env::var_os("TRTWEAKS_TEST_UPDATE_CHILD").is_some() {
        use std::io::Read;
        let _ = std::io::stdin().read(&mut [0; 1]);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("TR Tweaks teste.exe");
    let exe = std::env::current_exe().unwrap();
    std::fs::copy(&exe, &dest).unwrap();
    let mut child = Command::new(&dest)
        .args(["--exact", "updates::replace_running_copy"])
        .env("TRTWEAKS_TEST_UPDATE_CHILD", "1")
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

#[test]
fn portable_build_never_starts_an_update_job() {
    if option_env!("TRTWEAKS_RELEASE_REPO").is_none() {
        let mut updater = Updater::default();
        updater.check();
        assert!(!updater.busy());
        assert!(updater.note.is_empty());
    }
}
