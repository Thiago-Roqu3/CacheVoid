# Only attribute a medium to the Windows volume when its disk maps uniquely.
$cpu = @(Get-CimInstance Win32_Processor)
$ram = (Get-CimInstance Win32_PhysicalMemory | Measure-Object Capacity -Sum).Sum
$volume = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$env:SystemDrive'"
$medium='?'
$healthy=$false
try {
    $d=@(Get-Partition -DriveLetter $env:SystemDrive[0] | Get-Disk)
    if ($d.Count -eq 1 -and $d[0].BusType -in 'ATA','SATA','NVMe','SAS') {
        $p=@($d[0] | Get-PhysicalDisk)
        if ($p.Count -eq 1) {
            $medium=[string]$p[0].MediaType
            $healthy=$p[0].HealthStatus -eq 'Healthy' -and $d[0].HealthStatus -eq 'Healthy'
        }
    }
} catch {}
$svc=Get-Service -Name SysMain -ErrorAction SilentlyContinue
$sysmain=$svc.Status -eq 'Running' -and $svc.StartType -eq 'Automatic'
[pscustomobject]@{
    cpu=($cpu.Name -join ' + ');ram=[uint64]$ram;medium=$medium;healthy=$healthy
    drive=$env:SystemDrive;free=[uint64]$volume.FreeSpace;sysmain=$sysmain
    build=[int](Get-CimInstance Win32_OperatingSystem).BuildNumber
} | ConvertTo-Json -Compress
