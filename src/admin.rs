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

const SID: &str = "[Console]::Write([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)";
fn encode(task: &Task, sid: &str) -> io::Result<String> {
    use std::fmt::Write;
    let payload = serde_json::to_vec(&(sid, task))?;
    if payload.len() > 6000 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut encoded = String::with_capacity(2 * payload.len());
    for byte in payload {
        write!(&mut encoded, "{byte:02x}").unwrap();
    }
    Ok(encoded)
}
fn decode(hex: &str, expected: &str) -> io::Result<Task> {
    if hex.len() > 12000
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect::<Vec<_>>();
    let (sid, task): (String, Task) = serde_json::from_slice(&bytes)?;
    if sid.is_empty() || sid != expected {
        return Err(io::Error::other(
            "Use a mesma conta do Windows para confirmar a operação.",
        ));
    }
    Ok(task)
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
    let data = encode(&task, &crate::shell::run(SID)?)?;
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
        &crate::shell::run(SID)?,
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
    let data = encode(&Task::Maintenance(3), "sid").unwrap();
    assert!(matches!(decode(&data, "sid"), Ok(Task::Maintenance(3))));
    assert!(decode(&data, "other").is_err());
    for bad in ["", "f", "xx", "00", "é"] {
        assert!(decode(bad, "sid").is_err());
    }
    assert!(encode(&Task::Rollback("x".repeat(6001)), "sid").is_err());
}
