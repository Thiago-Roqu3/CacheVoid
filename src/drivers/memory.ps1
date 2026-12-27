$r = ConvertFrom-Json -InputObject $env:CACHEVOID_INPUT
$state = (Get-MMAgent).MemoryCompression
if ($state -isnot [bool] -or $state -ne $r.old) { throw 'MemoryCompression mudou. Atualize os dados.' }
if ($state) {
    $os = Get-CimInstance Win32_OperatingSystem
    $total = (Get-CimInstance Win32_PhysicalMemory | Measure-Object Capacity -Sum).Sum
    if ($total -le 8GB -or $os.FreePhysicalMemory -lt $os.TotalVisibleMemorySize * 0.2) { throw 'RAM insuficiente para o teste.' }
    Disable-MMAgent -MemoryCompression
} else {
    Enable-MMAgent -MemoryCompression
}
$current = (Get-MMAgent).MemoryCompression
if ($current -isnot [bool] -or $current -eq $state) {throw 'Verifique MemoryCompression após reiniciar.'}
ConvertTo-Json -InputObject $current
