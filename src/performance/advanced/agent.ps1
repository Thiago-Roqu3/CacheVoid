# Only a fixed set of MMAgent switches is available, even in an elevated process.
$request = ConvertFrom-Json -InputObject $env:TRTWEAKS_INPUT
$key = $request.key
if ($key -notin @('MemoryCompression','PageCombining','ApplicationLaunchPrefetching','ApplicationPreLaunch')) { throw 'MMAgent' }
$svc=Get-Service -Name SysMain
if ($svc.Status -ne 'Running' -or $svc.StartType -ne 'Automatic') { throw 'SysMain fora do modo automático ativo. Operação cancelada para preservar os outros recursos.' }
$current = (Get-MMAgent).$key
if ($current -isnot [bool] -or $request.old -isnot [bool] -or $current -ne $request.old) { throw 'MMAgent mudou. Atualize os dados.' }
if ($key -eq 'MemoryCompression') {
    $installed = (Get-CimInstance Win32_PhysicalMemory | Measure-Object Capacity -Sum).Sum
    if ($installed -le 8GB) { throw 'Sem restauração segura. Este teste exige mais de 8 GiB.' }
    $os = Get-CimInstance Win32_OperatingSystem
    if ($current -and ($os.TotalVisibleMemorySize -le 0 -or $os.FreePhysicalMemory -lt $os.TotalVisibleMemorySize * 0.2)) {
        throw 'Feche os aplicativos e confira a RAM antes de desativar a compactação. Requer mais de 8 GiB e 20% disponíveis.'
    }
}
$option = @{}
$option[$key] = $true
if ($current) { Disable-MMAgent @option } else { Enable-MMAgent @option }
$after = (Get-MMAgent).$key
if ($after -isnot [bool] -or $after -eq $current) { throw 'MMAgent não confirmado. Confira após reiniciar.' }
