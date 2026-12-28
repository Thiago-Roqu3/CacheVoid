# Read-only. Missing providers stay visible instead of being treated as zero.
function Probe($label,[scriptblock]$query) {
    try {
        $text = @(& $query)
        if ($text.Count -eq 0) { $text = @('—') }
        foreach ($line in $text) { "$label  ·  $line" }
    } catch { "$label  ·  ?  $($_.Exception.Message)" }
}
function Read-Details {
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
}

# Fetch both rows in one read. Separate readbacks still run for each commit.
$details = ''
if ($env:TRTWEAKS_INPUT -in 'Ram','Shell') {
    $details = @(Read-Details) -join [Environment]::NewLine
}
$active = $null
$values = @{}
$failure = ''
try {
    $svc = Get-Service -Name SysMain
    $active = $svc.Status -eq 'Running' -and $svc.StartType -eq 'Automatic'
    if ($active) {
        $agent = Get-MMAgent
        foreach ($key in 'MemoryCompression','PageCombining','ApplicationLaunchPrefetching','ApplicationPreLaunch') {
            if ($agent.$key -is [bool]) { $values[$key] = $agent.$key }
        }
    }
} catch {
    $failure = $_.Exception.Message
}
[pscustomobject]@{active=$active;values=$values;failure=$failure;details=$details} | ConvertTo-Json -Compress -Depth 3
