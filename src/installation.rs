use std::{env, io, path::Path, process::Command};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn dialog(text: &str, style: u32) -> i32 {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("TR Tweaks").as_ptr(),
            style,
        )
    }
}

pub fn handled() -> bool {
    let uninstall = env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--uninstall");
    if !uninstall
        && (cfg!(debug_assertions)
            || option_env!("CACHEVOID_RELEASE_REPO") != Some("Thiago-Roqu3/CacheVoid"))
    {
        return false;
    }
    match run(uninstall) {
        Ok(done) => done,
        Err(e) => {
            dialog(
                &format!(
                    "Falha ao {} o TR Tweaks.\n{e}",
                    if uninstall { "desinstalar" } else { "instalar" }
                ),
                MB_ICONERROR,
            );
            true
        }
    }
}

fn run(uninstall: bool) -> io::Result<bool> {
    let exe = env::current_exe()?;
    let root = env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    let programs = Path::new(&root).join("Programs");
    if !programs.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let legacy = programs.join(r"CacheVoid\CacheVoid.exe");
    let fresh = programs.join(r"TR Tweaks\TRTweaks.exe");
    // Keep existing shortcuts, startup commands and rollback backups functional.
    let (name, dest) = if !fresh.exists()
        && legacy.is_file()
        && registry_matches(
            "CacheVoid",
            "UninstallString",
            &format!("\"{}\" --uninstall", legacy.display()),
        ) {
        ("CacheVoid", legacy)
    } else {
        ("TR Tweaks", fresh)
    };
    let installed = exe.as_os_str().eq_ignore_ascii_case(dest.as_os_str());
    if uninstall {
        if !installed {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if dialog(
            "Desinstalar o TR Tweaks? Seus dados e backups serão preservados.",
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) != IDYES
        {
            return Ok(true);
        }
    } else if installed && registered(name) {
        return Ok(false);
    }
    let input = serde_json::json!({
        "name":name,"display":"TR Tweaks", "source":exe, "dest":dest, "version":env!("CARGO_PKG_VERSION"),
        "pid": if uninstall {std::process::id()} else {0}
    })
    .to_string();
    let script = include_str!("installation.ps1");
    if uninstall {
        crate::shell::command(script, &input)?.spawn()?;
        return Ok(true);
    }
    crate::shell::with_input(script, &input)?;
    if !installed {
        let _locked = validated_copy(&exe, &dest)?;
        let mut app = Command::new(&dest);
        if env::args_os().any(|arg| arg == "--tray") {
            app.arg("--tray");
        }
        app.spawn()?;
    }
    Ok(!installed)
}

fn validated_copy(source: &Path, dest: &Path) -> io::Result<std::fs::File> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(dest)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() != source.metadata()?.len() || meta.len() > 32 * 1024 * 1024 {
        return Err(io::Error::other("Tamanho da instalação divergente."));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut bytes)?;
    if crate::sha512_hex(&bytes) != crate::sha512_hex(&std::fs::read(source)?) {
        return Err(io::Error::other(
            "A cópia instalada difere do download. Abra o TR Tweaks pelo menu Iniciar.",
        ));
    }
    Ok(file)
}

#[test]
fn installation_rejects_changed_copy() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("original");
    let dest = dir.path().join("installed");
    std::fs::write(&source, b"good").unwrap();
    std::fs::copy(&source, &dest).unwrap();
    let lock = validated_copy(&source, &dest).unwrap();
    assert!(std::fs::write(&dest, b"test").is_err());
    drop(lock);
    std::fs::write(&dest, b"test").unwrap();
    assert!(validated_copy(&source, &dest).is_err());
}

fn registered(name: &str) -> bool {
    registry_matches(name, "DisplayVersion", env!("CARGO_PKG_VERSION"))
}
fn registry_matches(name: &str, field: &str, expected: &str) -> bool {
    use windows_sys::Win32::System::Registry::*;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let key = wide(&format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}"
    ));
    let expected = wide(expected);
    let mut value = [0u16; 1024];
    let mut size = std::mem::size_of_val(&value) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            wide(field).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    status == 0 && value[..size as usize / 2] == expected
}

#[test]
fn control_panel_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let name = format!("TR Tweaks Test {}", getrandom::u64().unwrap());
    let source = temp.path().join("download.exe");
    let dir = temp.path().join("Teste João ' &");
    let dest = dir.join("TRTweaks.exe");
    std::fs::write(&source, b"test").unwrap();
    let invoke = |pid: i32| {
        let data = serde_json::json!({"name":name,"source":source,"dest":dest,
            "version":env!("CARGO_PKG_VERSION"),"pid":pid,"test":true});
        crate::shell::with_input(include_str!("installation.ps1"), &data.to_string()).unwrap();
    };
    invoke(0);
    invoke(0);
    let sentinel = dir.join("keep.txt");
    std::fs::write(&sentinel, b"keep").unwrap();
    let present = registered(&name);
    let check = crate::shell::with_input(
        r#"
        $name=$env:CACHEVOID_INPUT
        $key=Get-ItemProperty -LiteralPath "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
        $link=Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
        if (!(Test-Path -LiteralPath $link)) {throw 'shortcut'}
        [Console]::Write($key.UninstallString)
    "#,
        &name,
    );
    invoke(i32::MAX);
    crate::shell::with_input(r#"if (Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) ($env:CACHEVOID_INPUT + '.lnk'))) {throw 'shortcut remained'}"#, &name).unwrap();
    assert!(present && !registered(&name));
    assert_eq!(
        check.unwrap(),
        format!("\"{}\" --uninstall", dest.display())
    );
    assert!(!dest.exists() && source.exists() && sentinel.exists());
}
