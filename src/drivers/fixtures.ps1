# Test doubles only. No WUA session, device modification or persistent backup.
$request = ConvertFrom-Json -InputObject $env:CACHEVOID_INPUT
$case = $request.case
$session = [pscustomobject]@{}
$chosen = [pscustomobject]@{ DriverHardwareID='PCI\EXAMPLE'; IsDownloaded=$true }
$device = [pscustomobject]@{ DeviceID='test'; Present=$true; HardwareID=@('PCI\EXAMPLE'); ConfigManagerErrorCode=0; IsSigned=$true; DeviceName='Fixture'; InfName='oem42.inf'; DriverVersion='1' }
function Get-CimInstance { param($ClassName, $OperationTimeoutSec)
    if ($case -eq 'missing') {return}
    if ($case -eq 'native') {$device.InfName='machine.inf'}
    $device.PSObject.Copy()
}
function Export-TestPackage {
    if ($case -eq 'blocked') {$global:LASTEXITCODE=5;return}
    $global:LASTEXITCODE=0
    if ($case -ne 'empty') {[IO.File]::WriteAllText([IO.Path]::Combine($package,'fixture.inf'),'mock')}
}
function New-TestCollection {
    $object=[pscustomobject]@{}
    $object | Add-Member ScriptMethod Add {param($item) return 0}
    $object
}
$session | Add-Member ScriptMethod CreateUpdateDownloader {
    $object=[pscustomobject]@{Updates=$null}
    $object | Add-Member ScriptMethod Download {
        if ($case -eq 'download') {return @{ResultCode=4}}
        return @{ResultCode=2}
    }
    $object
}
$session | Add-Member ScriptMethod CreateUpdateInstaller {
    $object=[pscustomobject]@{Updates=$null;AllowSourcePrompts=$true;ForceQuiet=$false;IsBusy=($case -eq 'busy')}
    $object | Add-Member ScriptMethod Install {
        if (!(Test-Path -LiteralPath ([IO.Path]::Combine($folder,'devices.json')))) {throw 'missing manifest'}
        $device.DriverVersion='2'
        $r=[pscustomobject]@{ResultCode=2;RebootRequired=$true}
        $r | Add-Member ScriptMethod GetUpdateResult {
            param($index)
            if ($case -eq 'partial'){return @{ResultCode=3;HResult=-1}}
            return @{ResultCode=2}
        }
        return $r
    }
    $object
}
