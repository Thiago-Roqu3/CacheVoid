use super::*;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
pub(super) fn rollback(item: &Change) -> io::Result<bool> {
    // History is untrusted. Match current PnP identity and version again before rollback.
    const CHECK: &str = r#"
    $r=ConvertFrom-Json -InputObject $env:CACHEVOID_INPUT
    $live=@(Get-CimInstance Win32_PnPSignedDriver | Where-Object {
        $_.DeviceID -eq $r.instance -and $_.DriverVersion -eq $r.new -and $_.DeviceName -eq $r.name -and
        $_.DeviceClass -in 'DISPLAY','NET','MEDIA','BLUETOOTH','USB','SYSTEM','PROCESSOR'
    })
    if ($live.Count -ne 1) { throw 'Driver alterado ou crítico. Use o Gerenciador de Dispositivos.' }
    "#;
    if item.instance.contains('\0')
        || item.instance.is_empty()
        || item.new.is_empty()
        || item.new == item.old
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    shell::with_input(CHECK, &serde_json::to_string(item)?)?;
    let id: Vec<u16> = item.instance.encode_utf16().chain([0]).collect();
    let mut device = SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };
    let mut reboot = 0;
    // The device set owns the SP_DEVINFO_DATA context until the call returns.
    unsafe {
        let set = SetupDiCreateDeviceInfoList(std::ptr::null(), std::ptr::null_mut());
        if set == -1 {
            return Err(io::Error::last_os_error());
        }
        let ok = SetupDiOpenDeviceInfoW(set, id.as_ptr(), std::ptr::null_mut(), 0, &mut device)
            != 0
            && DiRollbackDriver(
                set,
                &device,
                std::ptr::null_mut(),
                ROLLBACK_FLAG_NO_UI,
                &mut reboot,
            ) != 0;
        let error = io::Error::last_os_error();
        SetupDiDestroyDeviceInfoList(set);
        if !ok {
            return Err(error);
        }
    }
    Ok(reboot != 0)
}
