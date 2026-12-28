# Read-only. Missing providers stay visible instead of being treated as zero.
function Probe($label,[scriptblock]$query) {
    try {
        $text = @(& $query)
        if ($text.Count -eq 0) { $text = @('—') }
        foreach ($line in $text) { "$label  ·  $line" }
    } catch { "$label  ·  ?  $($_.Exception.Message)" }
}
if ($env:TRTWEAKS_INPUT -eq 'Shell') {
    Probe 'CPU' { (Get-CimInstance Win32_Processor).Name }
}
Probe 'DIMM' {
    Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
        '{0}  ·  {1:N1} GiB  ·  {2} MT/s' -f $_.DeviceLocator,($_.Capacity/1GB),$_.ConfiguredClockSpeed
    }
}
Probe 'pagefile.sys' {
    Get-CimInstance Win32_PageFileUsage | ForEach-Object {
        '{0}   {1} / {2} MiB   (peak {3} MiB)' -f $_.Name,$_.CurrentUsage,$_.AllocatedBaseSize,$_.PeakUsage
    }
}
if ($env:TRTWEAKS_INPUT -eq 'Ram') { return }
Probe 'Windows' {
    Get-Service -Name SysMain,EventLog,Winmgmt,MMCSS | ForEach-Object { "$($_.Name)  ·  $($_.Status)  ·  $($_.StartType)" }
}
Probe 'PerfOS' {
    $m=Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory
    if ($null -eq $m.AvailableMBytes) { throw 'Win32_PerfFormattedData_PerfOS_Memory' }
    "$($m.AvailableMBytes) MiB"
}
Probe 'WHEA · 7 d' {
    if ((Get-Service EventLog).Status -ne 'Running') { throw 'EventLog' }
    try {
        $events=@(Get-WinEvent -FilterHashtable @{LogName='System';ProviderName='Microsoft-Windows-WHEA-Logger';StartTime=(Get-Date).AddDays(-7)} -MaxEvents 100 -ErrorAction Stop)
        if ($events.Count -ge 100) { '100+' } else { $events.Count }
    } catch {
        if ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound,*') { '0' } else { throw }
    }
}
Probe 'Private MiB' {
    Get-Process | Sort-Object PrivateMemorySize64 -Descending | Select-Object -First 6 | ForEach-Object {
        '{0:N0}  ·  {1}  ·  PID {2}' -f ($_.PrivateMemorySize64/1MB),$_.ProcessName,$_.Id
    }
}
