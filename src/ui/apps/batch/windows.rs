use super::*;
use std::{path::PathBuf, ptr::null_mut};
use windows_sys::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn check(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

fn query(root: HKEY, path: &str, name: &str, buf: &mut [u8]) -> io::Result<(u32, usize)> {
    let mut kind = 0;
    let mut len = buf.len() as u32;
    let code = unsafe {
        RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_ANY | RRF_NOEXPAND,
            &mut kind,
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if matches!(code, 2 | 3) {
        return Ok((REG_NONE, 0));
    }
    check(code)?;
    // A real REG_NONE value is not the same as an absent entry.
    if kind == REG_NONE || len as usize > buf.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((kind, len as usize))
}

fn command(path: &str, name: &str) -> io::Result<Option<String>> {
    let mut buf = [0u8; 8192];
    let (kind, len) = query(HKEY_CURRENT_USER, path, name, &mut buf)?;
    if kind == REG_NONE {
        return Ok(None);
    }
    if kind != REG_SZ || len < 4 || !len.is_multiple_of(2) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let words: Vec<_> = buf[..len]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .collect();
    let Some((0, content)) = words.split_last() else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    if content.contains(&0) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(String::from_utf16(content).map_err(io::Error::other)?))
}
fn file(base: &str, sub: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(base)?).join(sub);
    (path.is_absolute() && path.is_file()).then_some(path)
}
fn installed(app: Product) -> bool {
    let local = |s| file("LOCALAPPDATA", s).is_some();
    let program =
        |s: &str| file("ProgramFiles", s).is_some() || file("ProgramFiles(x86)", s).is_some();
    match app {
        Brave => {
            local(r"BraveSoftware\Brave-Browser\Application\brave.exe")
                || program(r"BraveSoftware\Brave-Browser\Application\brave.exe")
        }
        Edge => {
            local(r"Microsoft\Edge\Application\msedge.exe")
                || program(r"Microsoft\Edge\Application\msedge.exe")
        }
        Discord => local(r"Discord\Discord.exe") || local(r"Discord\Update.exe"),
        Spotify => {
            file("APPDATA", r"Spotify\Spotify.exe").is_some()
                || local(r"Microsoft\WindowsApps\Spotify.exe")
                || local(r"Microsoft\WindowsApps\SpotifyAB.SpotifyMusic_zpdnekdrzrea0\Spotify.exe")
        }
        Teams => {
            local(r"Microsoft\Teams\Update.exe")
                || local(r"Microsoft\WindowsApps\ms-teams.exe")
                || crate::preferences::system::read(HKEY_CURRENT_USER, TEAMS_TASK, "State")
                    .is_ok_and(|s| s.is_some())
        }
        OneDrive => {
            local(r"Microsoft\OneDrive\OneDrive.exe") || program(r"Microsoft OneDrive\OneDrive.exe")
        }
        Office => ["WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE", "OUTLOOK.EXE"]
            .iter()
            .any(|exe| program(&format!(r"Microsoft Office\root\Office16\{exe}"))),
        Code => {
            local(r"Programs\Microsoft VS Code\Code.exe") || program(r"Microsoft VS Code\Code.exe")
        }
    }
}

fn known_command(app: Product, cmd: &str) -> bool {
    let cmd = cmd.trim();
    let (exe, args) = if let Some(quoted) = cmd.strip_prefix('"') {
        let Some(pair) = quoted.split_once('"') else {
            return false;
        };
        pair
    } else {
        cmd.split_once(char::is_whitespace).unwrap_or((cmd, ""))
    };
    let matches = |base, sub| {
        file(base, sub).is_some_and(|p| p.as_os_str().to_string_lossy().eq_ignore_ascii_case(exe))
    };
    let args = args.to_ascii_lowercase();
    match app {
        Discord => {
            matches("LOCALAPPDATA", r"Discord\Discord.exe")
                || (matches("LOCALAPPDATA", r"Discord\Update.exe") && args.contains("discord.exe"))
        }
        Spotify => matches("APPDATA", r"Spotify\Spotify.exe"),
        Teams => {
            matches("LOCALAPPDATA", r"Microsoft\Teams\Update.exe") && args.contains("teams.exe")
        }
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct Windows {
    #[cfg(test)]
    pub(super) sandbox: Option<String>,
}

impl Windows {
    fn location(&self, machine: bool, path: &str) -> (HKEY, String) {
        #[cfg(test)]
        if let Some(prefix) = &self.sandbox {
            return (HKEY_CURRENT_USER, format!(r"{prefix}\{machine}\{path}"));
        }
        (
            if machine {
                HKEY_LOCAL_MACHINE
            } else {
                HKEY_CURRENT_USER
            },
            path.to_owned(),
        )
    }
    pub(super) fn can_set_policy(&self) -> bool {
        let mut key = null_mut();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide(r"Software\Policies").as_ptr(),
                0,
                KEY_CREATE_SUB_KEY | KEY_SET_VALUE,
                &mut key,
            ) != 0
            {
                return false;
            }
            RegCloseKey(key);
        }
        true
    }
}

impl Registry for Windows {
    fn installed(&self, app: Product) -> bool {
        #[cfg(test)]
        if self.sandbox.is_some() {
            return true;
        }
        installed(app)
    }
    fn source(&self, rule: Rule) -> io::Result<Option<String>> {
        if !matches!(rule.goal, Goal::Startup) {
            return Ok(None);
        }
        let (_, path) = self.location(false, RUN);
        let Some(cmd) = command(&path, rule.name)? else {
            return Ok(None);
        };
        if !known_command(rule.app, &cmd) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(crate::sha256_hex(cmd.as_bytes())))
    }
    fn read(&self, rule: Rule, machine: bool) -> io::Result<Value> {
        let (root, path) = self.location(machine, rule.path);
        let mut b = [0; 64];
        let (kind, len) = query(root, &path, rule.name, &mut b)?;
        Ok(match (kind, len) {
            (REG_NONE, 0) => Value::Missing,
            (REG_DWORD, 4) => Value::Number(u32::from_le_bytes(b[..4].try_into().unwrap())),
            (REG_SZ, 8) if b[..8] == *b"o\0f\0f\0\0\0" => Value::Off,
            (REG_BINARY, 12) => Value::Startup(b[..12].try_into().unwrap()),
            _ => Value::Other,
        })
    }
    fn write(&mut self, rule: Rule, value: &Value) -> io::Result<()> {
        let (root, path) = self.location(false, rule.path);
        let path = wide(&path);
        let name = wide(rule.name);
        let (kind, data): (u32, &[u8]) = match value {
            Value::Missing => {
                return check(unsafe { RegDeleteKeyValueW(root, path.as_ptr(), name.as_ptr()) });
            }
            Value::Number(v) => (REG_DWORD, &v.to_le_bytes()),
            Value::Off => (REG_SZ, b"o\0f\0f\0\0\0"),
            Value::Startup(b) => (REG_BINARY, b),
            Value::Other => return Err(io::ErrorKind::InvalidData.into()),
        };
        check(unsafe {
            RegSetKeyValueW(
                root,
                path.as_ptr(),
                name.as_ptr(),
                kind,
                data.as_ptr().cast(),
                data.len() as u32,
            )
        })
    }
}
