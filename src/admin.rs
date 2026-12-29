//! One request per UAC process. No paths, script text or arbitrary commands.
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Task {
    GeForce(String, u32, u64, Option<crate::performance::Replay>),
    AmdGraphics(crate::performance::AmdGraphicsRequest),
    Intel3d(crate::performance::IntelRequest),
    Nvidia(crate::performance::NvidiaRequest),
    Radeon(String, Option<crate::performance::RadeonSelection>),
    Maintenance(usize),
    Advanced(crate::performance::advanced::Machine, Option<String>),
    Policy(usize, u8),
    Apps(bool, String),
    Protection(bool, u8),
    Energy(String, bool),
    Tcp(String),
    Dns(
        String,
        bool,
        Vec<std::net::IpAddr>,
        Vec<std::net::IpAddr>,
        bool,
    ),
    Driver(String, i32),
    Rollback(String),
    Compression(bool),
}
pub fn fingerprint<T: Serialize>(value: &T) -> io::Result<String> {
    Ok(crate::sha256_hex(&serde_json::to_vec(value)?))
}
pub fn elevated() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

const TASK_LIMIT: usize = 6000;
const HEX_LIMIT: usize = 16000;

fn account() -> io::Result<Vec<u8>> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{
            GetLengthSid, GetTokenInformation, IsValidSid, SECURITY_MAX_SID_SIZE, TOKEN_QUERY,
            TOKEN_USER, TokenUser,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    const WORDS: usize =
        (size_of::<TOKEN_USER>() + SECURITY_MAX_SID_SIZE as usize).div_ceil(size_of::<usize>());
    let mut buf = [0usize; WORDS];
    let mut len = 0;
    let mut token = std::ptr::null_mut();
    // TokenUser returns a TOKEN_USER and its SID in the same, pointer-aligned buffer.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as u32,
            &mut len,
        );
        let error = (ok == 0).then(io::Error::last_os_error);
        CloseHandle(token);
        if let Some(error) = error {
            return Err(error);
        }
        if (len as usize) < size_of::<TOKEN_USER>() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let sid = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        if sid.is_null() || IsValidSid(sid) == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(std::slice::from_raw_parts(sid.cast::<u8>(), GetLengthSid(sid) as usize).to_vec())
    }
}
fn context(sid: &[u8]) -> io::Result<Vec<u8>> {
    if sid.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok([b"TR Tweaks/admin/v1/".as_slice(), sid].concat())
}
fn encode(task: &Task, sid: &[u8]) -> io::Result<String> {
    use std::fmt::Write;
    let payload = zeroize::Zeroizing::new(serde_json::to_vec(task)?);
    if payload.len() > TASK_LIMIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let sealed = crate::protection::seal(&payload, &context(sid)?)?;
    if sealed.len() > HEX_LIMIT / 2 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut encoded = String::with_capacity(2 * sealed.len());
    for byte in sealed.iter() {
        write!(&mut encoded, "{byte:02x}").unwrap();
    }
    Ok(encoded)
}
fn decode(hex: &str, expected: &[u8]) -> io::Result<Task> {
    if hex.len() > HEX_LIMIT
        || hex.is_empty()
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect::<Vec<_>>();
    // This provides confidentiality, not authorization. Keep all task-specific
    // validation and the elevated confirmation even for a valid envelope.
    let plain = crate::protection::open(&bytes, &context(expected)?, TASK_LIMIT).map_err(|_| {
        io::Error::other("Pedido inválido. Confirme a operação com a mesma conta do Windows.")
    })?;
    Ok(serde_json::from_slice(&plain)?)
}
pub fn request(task: Task) -> io::Result<String> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    let exe = std::env::current_exe()?;
    // Keep this image in place while the OS resolves it for UAC.
    let _image = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&exe)?;
    let data = encode(&task, &account()?)?;
    let mut cmd = crate::shell::command(
        r#"
$p=Start-Process -FilePath $env:TRTWEAKS_EXE -ArgumentList @('--admin-task',$env:TRTWEAKS_INPUT) -Verb RunAs -PassThru -Wait
if ($p.ExitCode -ne 73) {throw 'Operação cancelada ou incompleta. Confira o estado antes de repetir.'}
"#,
        &data,
    )?;
    let out = cmd.env("TRTWEAKS_EXE", exe).output()?;
    if !out.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(crate::localized!(
        "Operação concluída.",
        "Operation completed.",
        "Operación completada."
    ))
}
pub fn confirm(description: &str) -> io::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if !elevated()
        || crate::installation::dialog(
            &format!("TR Tweaks • Administrador\n\n{description}\n\nConfirmar esta operação?"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) != IDYES
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
fn dispatch() -> io::Result<String> {
    if !elevated() || std::env::args_os().count() != 3 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let arg = std::env::args_os().nth(2).unwrap();
    let task = decode(
        arg.to_str().ok_or(io::ErrorKind::InvalidInput)?,
        &account()?,
    )?;
    match task {
        Task::GeForce(uuid, pid, key, replay) => {
            crate::performance::run_geforce(uuid, pid, key, replay)?
        }
        Task::AmdGraphics(req) => crate::performance::run_graphics(req)?,
        Task::Intel3d(req) => crate::performance::run_intel3d(req)?,
        Task::Nvidia(req) => crate::performance::run_nvidia(req)?,
        Task::Radeon(id, selection) => crate::performance::run_radeon(id, selection)?,
        Task::Maintenance(i) => return crate::diagnostics::maintenance_task(i),
        Task::Advanced(item, hash) => {
            crate::performance::advanced::run_machine(item, hash.as_deref())?
        }
        Task::Policy(i, s) => crate::preferences::system::run_policy(i, s)?,
        Task::Apps(undo, hash) => crate::ui::apps::elevated(undo, &hash)?,
        Task::Protection(vbs, s) => {
            crate::preferences::system::protections::run_protection(vbs, s)?
        }
        Task::Energy(hash, undo) => crate::diagnostics::energy::run_plan(&hash, undo)?,
        Task::Tcp(hash) => crate::internet::run_tcp(&hash)?,
        Task::Dns(key, v6, old, new, restore) => {
            crate::dns::run_dns(&key, v6, &old, &new, restore)?
        }
        driver => return crate::drivers::run_device(driver),
    }
    Ok(String::new())
}
pub fn handle() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if std::env::args_os()
        .nth(1)
        .is_none_or(|a| a != "--admin-task")
    {
        return;
    }
    match dispatch() {
        Ok(message) => {
            if !message.is_empty() {
                crate::installation::dialog(&message, MB_ICONINFORMATION);
            }
            std::process::exit(73)
        }
        Err(err) => {
            crate::installation::dialog(&err.to_string(), MB_ICONERROR);
            std::process::exit(1)
        }
    }
}
#[test]
fn bounded_request_requires_same_user() {
    let user = account().unwrap();
    let real = encode(&Task::Maintenance(3), &user).unwrap();
    assert!(matches!(
        decode(&real, &account().unwrap()),
        Ok(Task::Maintenance(3))
    ));
    assert!(decode(&real[..real.len() - 4], &user).is_err());
    assert!(decode(&"0".repeat(HEX_LIMIT + 2), &user).is_err());
    let data = encode(&Task::Maintenance(3), b"sid").unwrap();
    assert!(matches!(decode(&data, b"sid"), Ok(Task::Maintenance(3))));
    assert!(decode(&data, b"other").is_err());
    for bad in ["", "f", "xx", "00", "é"] {
        assert!(decode(bad, b"sid").is_err());
    }
    assert!(encode(&Task::Rollback("x".repeat(6001)), b"sid").is_err());
}
