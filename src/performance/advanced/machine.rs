use super::{Review, tr};
use crate::{
    admin,
    preferences::system::{read, write},
    shell,
};
use serde::{Deserialize, Serialize};
use std::io;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
    System::{Registry::HKEY_LOCAL_MACHINE as HKLM, Threading::CreateMutexW},
};

pub(super) const MEMORY: &str =
    r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
const BACKUP: &str = r"SOFTWARE\TR Tweaks\Advanced\v1";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Machine {
    Compression,
    Combining,
    Prefetch,
    Prelaunch,
    Executive,
    Cache,
}

#[derive(Deserialize)]
pub(super) struct AgentReport {
    active: Option<bool>,
    values: std::collections::BTreeMap<String, bool>,
    failure: String,
    pub(super) details: String,
}
impl AgentReport {
    pub(super) fn read(mode: &str) -> io::Result<Self> {
        let json = shell::with_input(include_str!("report.ps1"), mode)?;
        Ok(serde_json::from_str(&json)?)
    }
    fn value(&self, item: Machine) -> io::Result<Option<u32>> {
        if item.registry() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if self.active == Some(false) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                tr!(
                    "SysMain fora do modo automático ativo. Ajuste preservado.",
                    "SysMain is not running in automatic mode. Setting kept.",
                    "SysMain no está activo en modo automático. Se conserva el ajuste."
                ),
            ));
        }
        if !self.failure.is_empty() {
            return Err(io::Error::other(self.failure.clone()));
        }
        if self.active == Some(true)
            && let Some(&v) = self.values.get(item.key())
        {
            return Ok(Some(u32::from(v)));
        }
        Err(io::Error::other(format!("Get-MMAgent · {} ?", item.key())))
    }
}

impl Machine {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Compression => "MemoryCompression",
            Self::Combining => "PageCombining",
            Self::Prefetch => "ApplicationLaunchPrefetching",
            Self::Prelaunch => "ApplicationPreLaunch",
            Self::Executive => "DisablePagingExecutive",
            Self::Cache => "LargeSystemCache",
        }
    }
    pub(super) fn registry(self) -> bool {
        matches!(self, Self::Executive | Self::Cache)
    }
    fn read(self) -> io::Result<Option<u32>> {
        if self.registry() {
            return read(HKLM, MEMORY, self.key());
        }
        AgentReport::read("State")?.value(self)
    }
    pub(super) fn preview(self, report: &AgentReport) -> io::Result<Review> {
        self.review(report.value(self)?, read(HKLM, BACKUP, self.key())?)
    }
    fn change(self, before: u32, after: u32) -> io::Result<()> {
        if self.registry() {
            return write(HKLM, MEMORY, self.key(), Some(before), Some(after));
        }
        shell::with_input(
            include_str!("agent.ps1"),
            &serde_json::json!({"key":self.key(),"old":before==1}).to_string(),
        )?;
        Ok(())
    }
    fn review(self, current: Option<u32>, old: Option<u32>) -> io::Result<Review> {
        let target = u32::from(!self.registry());
        if old.is_some_and(|v| v != 1 - target)
            || current.is_some_and(|v| v > 1)
            || (old.is_some() && current.is_none())
        {
            return Err(io::Error::other("Valor externo ou backup incompatível"));
        }
        // Never manufacture an absent HKLM override. Both supported overrides
        // are eligible only when they already exist as DWORD 1.
        let value = |v: Option<u32>| v.map_or_else(|| "—".into(), |n| n.to_string());
        let dest = current.map(|_| old.unwrap_or(target));
        Ok(Review::new(value(current), value(dest), old.is_some()))
    }
    pub(super) fn inspect(self) -> io::Result<Review> {
        self.review(self.read()?, read(HKLM, BACKUP, self.key())?)
    }
    pub(super) fn execute(self, view: &Review) -> io::Result<String> {
        let hash = admin::fingerprint(&(self, view))?;
        if !admin::elevated() {
            admin::request(admin::Task::Advanced(self, Some(hash)))?;
        } else {
            run_machine(self, Some(&hash))?;
        }
        Ok(tr!(
            "Verificado. Reinicie o Windows e confira o estado.",
            "Verified. Restart Windows and check the setting.",
            "Verificado. Reinicia Windows y comprueba el estado."
        ))
    }
}

// A named handle serializes machine changes across sessions. No user-provided
// path, registry key or PowerShell expression crosses the elevation boundary.
struct Guard(windows_sys::Win32::Foundation::HANDLE);
impl Guard {
    fn get() -> io::Result<Self> {
        let h = unsafe {
            CreateMutexW(
                std::ptr::null(),
                0,
                windows_sys::w!(r"Global\TRTweaks.Advanced.v1"),
            )
        };
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let guard = Self(h);
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(guard)
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub(crate) fn run_machine(item: Machine, hash: Option<&str>) -> io::Result<()> {
    let view = item.inspect()?;
    // Some Windows editions deny even Get-MMAgent to a standard token.
    // In that case show the first preview here, after elevation. Never run
    // a registry operation without the original non-elevated snapshot.
    if hash.is_none() && item.registry() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if let Some(hash) = hash
        && admin::fingerprint(&(item, &view))? != hash
    {
        return Err(io::Error::other("Revisão desatualizada"));
    }
    if !view.can_apply() {
        return Err(io::Error::other(format!("{} · já configurado", item.key())));
    }
    admin::confirm(&format!(
        "{}   {} → {}\n{}\nTodos os usuários. Pode exigir reinicialização.",
        item.key(),
        view.before,
        view.after,
        if view.undo {
            "Restaurar backup"
        } else {
            "Criar backup e aplicar"
        }
    ))?;
    let _guard = Guard::get()?;
    transact(
        item,
        &view,
        || item.read(),
        |a, b| item.change(a, b),
        || read(HKLM, BACKUP, item.key()),
        |a, b| write(HKLM, BACKUP, item.key(), a, b),
    )
}

fn transact(
    item: Machine,
    expected: &Review,
    read_value: impl Fn() -> io::Result<Option<u32>>,
    set_value: impl Fn(u32, u32) -> io::Result<()>,
    read_backup: impl Fn() -> io::Result<Option<u32>>,
    save: impl Fn(Option<u32>, Option<u32>) -> io::Result<()>,
) -> io::Result<()> {
    let old = read_backup()?;
    let current = read_value()?;
    item.review(current, old)?.check(expected)?;
    let before = current.ok_or(io::ErrorKind::InvalidData)?;
    let after = old.unwrap_or(1 - before);
    if old.is_none() {
        save(None, Some(before))?;
    }
    if read_backup()? != Some(old.unwrap_or(before)) || read_value()? != current {
        return Err(io::Error::other("Estado alterado durante a revisão"));
    }
    if before != after {
        set_value(before, after)?;
    }
    if read_value()? != Some(after) {
        return Err(io::Error::other(
            "Estado não confirmado. Backup preservado.",
        ));
    }
    if old.is_some() {
        save(old, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Machine::*;
    use std::cell::Cell;

    #[test]
    fn backups_survive_failure_and_require_a_verified_restore() {
        for item in [
            Compression,
            Combining,
            Prefetch,
            Prelaunch,
            Executive,
            Cache,
        ] {
            let original = u32::from(item.registry());
            let current = Cell::new(Some(original));
            let backup = Cell::new(None);
            let preview = || item.review(current.get(), backup.get()).unwrap();
            let run = |view: &Review, fail_save: bool, skip_write: bool| {
                transact(
                    item,
                    view,
                    || Ok(current.get()),
                    |a, b| {
                        assert_eq!(current.get(), Some(a));
                        assert_eq!(backup.get(), Some(original));
                        if !skip_write {
                            current.set(Some(b));
                        }
                        Ok(())
                    },
                    || Ok(backup.get()),
                    |old, new| {
                        if fail_save {
                            return Err(io::ErrorKind::PermissionDenied.into());
                        }
                        assert_eq!(backup.get(), old);
                        backup.set(new);
                        Ok(())
                    },
                )
            };
            let first = preview();
            assert!(run(&first, true, false).is_err());
            assert_eq!(current.get(), Some(original));
            assert!(run(&first, false, true).is_err());
            assert_eq!(backup.get(), Some(original));
            assert!(run(&first, false, false).is_err());
            run(&preview(), false, false).unwrap();
            assert_eq!(backup.get(), None);
            run(&first, false, false).unwrap();
            assert_eq!(current.get(), Some(1 - original));
            let undo = preview();
            assert!(run(&undo, false, true).is_err());
            assert_eq!(backup.get(), Some(original));
            run(&undo, false, false).unwrap();
            assert_eq!(current.get(), Some(original));
            assert_eq!(backup.get(), None);
            current.set(Some(1 - original));
            assert!(run(&first, false, false).is_err());
            assert!(!preview().can_apply());
            assert!(!item.review(None, None).unwrap().can_apply());
            assert!(item.review(None, Some(original)).is_err());
            assert!(item.review(Some(2), None).is_err());
            assert!(item.review(Some(original), Some(1 - original)).is_err());
        }
    }

    #[test]
    fn live_registry_roundtrip_in_disposable_user_key() {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER as root, RegDeleteKeyW};
        let path = format!(
            r"Software\TRTweaks-advanced-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let key = Executive.key();
        write(root, &path, key, None, Some(1)).unwrap();
        for (before, after) in [(1, 0), (0, 1)] {
            let rv = || read(root, &path, key);
            let rb = || read(root, &path, "backup");
            let view = Executive.review(rv().unwrap(), rb().unwrap()).unwrap();
            assert_eq!(rv().unwrap(), Some(before));
            transact(
                Executive,
                &view,
                rv,
                |a, b| write(root, &path, key, Some(a), Some(b)),
                rb,
                |a, b| write(root, &path, "backup", a, b),
            )
            .unwrap();
            assert_eq!(rv().unwrap(), Some(after));
            assert_eq!(rb().unwrap(), (before == 1).then_some(1));
        }
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        assert_eq!(unsafe { RegDeleteKeyW(root, path.as_ptr()) }, 0);
    }

    #[test]
    fn simulated_agent_and_memory_guard() {
        let script=r#"
            $script:data=@{}
            function Get-Service { [pscustomobject]@{Status='Running';StartType='Automatic'} }
            function Get-MMAgent { $script:data }
            function Get-CimInstance {param($ClassName)
                [pscustomobject]@{Capacity=16GB;FreePhysicalMemory=$script:available;TotalVisibleMemorySize=10000}
            }
            function Enable-MMAgent {param([switch]$MemoryCompression,[switch]$PageCombining,[switch]$ApplicationLaunchPrefetching,[switch]$ApplicationPreLaunch)
                foreach($n in $PSBoundParameters.Keys){$script:data[$n]=$true}
            }
            function Disable-MMAgent {param([switch]$MemoryCompression,[switch]$PageCombining,[switch]$ApplicationLaunchPrefetching,[switch]$ApplicationPreLaunch)
                foreach($n in $PSBoundParameters.Keys){$script:data[$n]=$false}
            }
            function Invoke-TestSetting {
                param($key,$old)
                $env:TRTWEAKS_INPUT=ConvertTo-Json -InputObject @{key=$key;old=$old}
                __AGENT__
            }
            $script:available=4000
            foreach ($k in 'MemoryCompression','PageCombining','ApplicationLaunchPrefetching','ApplicationPreLaunch') {
                $script:data[$k]=$false
                Invoke-TestSetting $k $false
                if (!$script:data[$k]) {throw 'enable'}
                Invoke-TestSetting $k $true
                if ($script:data[$k]) {throw 'disable'}
            }
            $script:data['MemoryCompression']=$true
            $script:available=1000
            foreach($k in 'MemoryCompression','Other') {
                $failed=$false
                try { Invoke-TestSetting $k $true } catch { $failed=$true }
                if (!$failed) {throw 'guard'}
            }
            if (!$script:data['MemoryCompression']) {throw 'memory'}
            $script:data['MemoryCompression']=$false
            function Get-CimInstance {param($ClassName)
                [pscustomobject]@{Capacity=8GB;FreePhysicalMemory=5000;TotalVisibleMemorySize=10000}
            }
            $failed=$false
            try { Invoke-TestSetting 'MemoryCompression' $false } catch { $failed=$true }
            if (!$failed -or $script:data['MemoryCompression']) {throw 'capacity'}
            function Get-Service { [pscustomobject]@{Status='Stopped';StartType='Manual'} }
            $failed=$false
            try { Invoke-TestSetting 'PageCombining' $false } catch { $failed=$true }
            if (!$failed -or $script:data['PageCombining']) {throw 'SysMain'}
            [Console]::Write('verified')
        "#.replace("__AGENT__",include_str!("agent.ps1"));
        assert_eq!(shell::run(&script).unwrap().trim(), "verified");
    }
}

#[test]
fn missing_or_unavailable_agent_values_never_mean_disabled() {
    let mut report:AgentReport=serde_json::from_str(r#"{"active":true,"values":{"MemoryCompression":false,"PageCombining":true},"failure":"","details":""}"#).unwrap();
    assert_eq!(report.value(Machine::Compression).unwrap(), Some(0));
    assert_eq!(report.value(Machine::Combining).unwrap(), Some(1));
    assert!(report.value(Machine::Prefetch).is_err());
    assert!(report.value(Machine::Executive).is_err());
    report.active = None;
    assert!(report.value(Machine::Combining).is_err());
    report.active = Some(false);
    assert_eq!(
        report.value(Machine::Combining).unwrap_err().kind(),
        io::ErrorKind::Unsupported
    );
}
