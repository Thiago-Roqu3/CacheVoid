# Only collect device characteristics. Do not collect serial numbers or user names.
$cpu = (Get-ItemProperty -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').ProcessorNameString
$modules = @()
$controllers = @()
$sensors = @()
$thermal = @()
try {
    $modules = @(Get-CimInstance Win32_PhysicalMemory -OperationTimeoutSec 5 | ForEach-Object {
        @{ size=[uint64]$_.Capacity; speed=[int]$_.ConfiguredClockSpeed; kind=[int]$_.SMBIOSMemoryType }
    })
} catch {}
try {
    $controllers = @(Get-CimInstance Win32_VideoController -OperationTimeoutSec 5 | ForEach-Object {
        @{ name=[string]$_.Name; driver=[string]$_.DriverVersion; problem=[int]$_.ConfigManagerErrorCode }
    })
} catch {}
try {
    $sensors = @(Get-CimInstance -Namespace root\LibreHardwareMonitor -ClassName Sensor -Filter "SensorType='Temperature'" -OperationTimeoutSec 4 |
        Where-Object { $_.Name -match 'CPU Package|CPU Core Max|CPU \(Tctl/Tdie\)|GPU Core|GPU Hot Spot' -and $_.Value -gt 0 -and $_.Value -lt 150 } |
        ForEach-Object { '{0}  {1:N0} °C' -f $_.Name, $_.Value })
} catch {}
try {
    $smi = [IO.Path]::Combine([Environment]::SystemDirectory, 'nvidia-smi.exe')
    if (($controllers.name -match 'NVIDIA') -and [IO.File]::Exists($smi)) {
        [xml]$report = & $smi -q -x
        $thermal = @($report.nvidia_smi_log.gpu | ForEach-Object {
            $reasons = $_.clocks_event_reasons
            @{ gpu=[string]$_.product_name; temp=[string]$_.temperature.gpu_temp; bar=[string]$_.bar1_memory_usage.total; vram=[string]$_.fb_memory_usage.total; used=[string]$_.fb_memory_usage.used; clock=[string]$_.clocks.graphics_clock
               throttled=($reasons.clocks_event_reason_sw_thermal_slowdown -eq 'Active' -or $reasons.clocks_event_reason_hw_thermal_slowdown -eq 'Active') }
        })
    }
} catch {}
@{cpu=([string]$cpu).Trim(); modules=$modules; controllers=$controllers; sensors=$sensors; thermal=$thermal} | ConvertTo-Json -Depth 5 -Compress
