$cpu = Get-CimInstance Win32_Processor -OperationTimeoutSec 8 | Select-Object -First 1
$board = Get-CimInstance Win32_BaseBoard -OperationTimeoutSec 8 | Select-Object -First 1
$bios = Get-CimInstance Win32_BIOS -OperationTimeoutSec 8 | Select-Object -First 1
$os = Get-CimInstance Win32_OperatingSystem -OperationTimeoutSec 8
$computer = Get-CimInstance Win32_ComputerSystem -OperationTimeoutSec 8
$memory = @(Get-CimInstance Win32_PhysicalMemory -OperationTimeoutSec 8)
$compression = $null
try { $compression = (Get-MMAgent).MemoryCompression } catch {}
$chip = @()
try {
    $chip = @(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue |
      Where-Object DisplayName -Match 'AMD Chipset Software|Intel.*Chipset Device Software' |
      ForEach-Object { '{0}   {1}' -f $_.DisplayName,$_.DisplayVersion })
} catch {}
$devices = @(Get-CimInstance Win32_PnPSignedDriver -OperationTimeoutSec 10 | Where-Object {
    $_.DeviceClass -in 'DISPLAY','NET','MEDIA','BLUETOOTH','USB','HDC','SCSIADAPTER','PROCESSOR','SYSTEM' -and
    $_.DeviceID -match '^(PCI|USB|HDAUDIO|ACPI|BTH|INTELAUDIO)\\'
} | ForEach-Object {
    @{ name=[string]$_.DeviceName; class=[string]$_.DeviceClass; version=[string]$_.DriverVersion; inf=[string]$_.InfName; hw=[string]$_.HardwareID; signed=[bool]$_.IsSigned }
})
$issues = @(Get-CimInstance Win32_PnPEntity -Filter 'ConfigManagerErrorCode <> 0' -OperationTimeoutSec 8 |
  Where-Object { $_.Present -and $_.ConfigManagerErrorCode -ne 22 } |
  ForEach-Object { '{0}   ·   {1}' -f $_.Name,$_.ConfigManagerErrorCode })
@{
    vendor=[string]$board.Manufacturer; board=[string]$board.Product; revision=[string]$board.Version
    system=([string]$computer.Manufacturer+' '+[string]$computer.Model)
    bios=[string]$bios.SMBIOSBIOSVersion; date=if($bios.ReleaseDate){$bios.ReleaseDate.ToString('yyyy-MM-dd')}else{''}
    os=('{0}   {1}   {2}' -f $os.Caption,$os.BuildNumber,$os.OSArchitecture)
    cpu=([string]$cpu.Name).Trim(); cores=[int]$cpu.NumberOfCores; threads=[int]$cpu.NumberOfLogicalProcessors
    bytes=[uint64]($memory | Measure-Object Capacity -Sum).Sum; available=[uint64]$os.FreePhysicalMemory * 1024
    modules=@($memory | ForEach-Object { '{0} GiB   ·   {1} MT/s' -f ($_.Capacity/1GB),$_.ConfiguredClockSpeed })
    compression=$compression; chip=$chip; devices=$devices; issues=$issues
} | ConvertTo-Json -Depth 5 -Compress
