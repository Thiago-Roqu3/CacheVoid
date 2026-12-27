# Called only after a new, exact WUA search. No caller-supplied filesystem paths.
$matchesNow = @(Get-CimInstance Win32_PnPEntity -OperationTimeoutSec 10 | Where-Object {
    $_.Present -and ($_.HardwareID -contains $chosen.DriverHardwareID -or $_.CompatibleID -contains $chosen.DriverHardwareID)
})
if (!$matchesNow.Count -or @($matchesNow | Where-Object { $_.PNPClass -and $_.PNPClass -ne $chosen.DriverClass }).Count) { throw 'Dispositivo ausente' }
$before = @(Get-CimInstance Win32_PnPSignedDriver -OperationTimeoutSec 10 | Where-Object {
    $matchesNow.DeviceID -contains $_.DeviceID
})
if ($before.Count -ne $matchesNow.Count -or !$before.Count) { throw 'Backup indisponível. Use o Windows Update.' }
$installer = $session.CreateUpdateInstaller()
if ($installer.IsBusy -or $installer.RebootRequiredBeforeInstallation) {throw 'Windows Update ocupado ou reinício pendente.'}
if (@($before | Where-Object { $_.InfName -notmatch '^oem[0-9]+\.inf$' }).Count) {throw 'Driver sem backup exportável. Use o Windows Update.'}
$folder = [IO.Path]::Combine([Environment]::GetFolderPath('ProgramFiles'),'CacheVoid-Backup-'+[guid]::NewGuid().ToString('D'))
[void][IO.Directory]::CreateDirectory($folder)
$tool = [IO.Path]::Combine([Environment]::SystemDirectory,'pnputil.exe')
foreach ($inf in @($before.InfName | Sort-Object -Unique)) {
    $package=[IO.Path]::Combine($folder,$inf)
    [void][IO.Directory]::CreateDirectory($package)
    & $tool /export-driver $inf $package | Out-Null
    if ($LASTEXITCODE -ne 0 -or !(Get-ChildItem -LiteralPath $package -Filter '*.inf' -Recurse -File)) {throw 'Falha ao exportar driver'}
}

$before | Select-Object DeviceID,DeviceName,InfName,DriverVersion | ConvertTo-Json | Set-Content -LiteralPath ([IO.Path]::Combine($folder,'devices.json')) -Encoding UTF8
try {
    $collection = New-Object -ComObject Microsoft.Update.UpdateColl
    [void]$collection.Add($chosen)
    $downloader = $session.CreateUpdateDownloader()
    $downloader.Updates = $collection
    $download = $downloader.Download()
    if ([int]$download.ResultCode -ne 2 -or !$chosen.IsDownloaded) {throw 'O Windows não validou o download.'}
    $installer.Updates = $collection
    $installer.AllowSourcePrompts = $false
    $installer.ForceQuiet = $true
    $result = $installer.Install()
    $one = $result.GetUpdateResult(0)
    if ([int]$result.ResultCode -ne 2 -or [int]$one.ResultCode -ne 2) {throw ('Windows Update HRESULT '+$one.HResult)}
    $after = @(Get-CimInstance Win32_PnPSignedDriver -OperationTimeoutSec 10)
    $active = @(Get-CimInstance Win32_PnPEntity -OperationTimeoutSec 10 | Where-Object {$_.ConfigManagerErrorCode -eq 0 -and $_.Present})
    $items = @($before | ForEach-Object {
        $old=$_
        $new=$after | Where-Object DeviceID -eq $old.DeviceID | Select-Object -First 1
        @{ instance=$old.DeviceID; name=$old.DeviceName; old=[string]$old.DriverVersion; new=[string]$new.DriverVersion
           ok=($active.DeviceID -contains $old.DeviceID -and $new.IsSigned -eq $true) }
    })
    @{folder=$folder; reboot=[bool]$result.RebootRequired; items=$items} | ConvertTo-Json -Depth 4 -Compress
} catch {throw ("Backup: "+$folder+"  "+$_.Exception.Message)}
