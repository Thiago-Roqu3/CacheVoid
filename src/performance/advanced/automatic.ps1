# Read-only. Multiple memory entries cannot prove physical channel count.
$cpu=@(Get-CimInstance Win32_Processor)
$mem=@()
$mobile=$false
try {
    $mem=@(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
        [pscustomobject]@{size=[uint64]$_.Capacity; rate=[uint32]$_.ConfiguredClockSpeed; kind=[int]$_.SMBIOSMemoryType}
    })
} catch {}
try {
    $mobile=@((Get-CimInstance Win32_SystemEnclosure).ChassisTypes | Where-Object {$_ -in 8,9,10,11,14,30,31,32}).Count -gt 0
    if (-not $mobile) { $mobile=(Get-CimInstance Win32_ComputerSystem).PCSystemType -eq 2 }
} catch {}
[pscustomobject]@{
    cpu=($cpu.Name -join ' + ')
    supported=($cpu.Count -eq 1 -and $cpu[0].Manufacturer -in 'GenuineIntel','AuthenticAMD')
    mobile=$mobile
    memory=$mem
    build=[uint32](Get-CimInstance Win32_OperatingSystem).BuildNumber
} | ConvertTo-Json -Compress -Depth 3
