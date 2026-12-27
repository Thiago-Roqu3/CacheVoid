# The configured Windows Update service selects compatible, non-hidden offers.
$session = New-Object -ComObject Microsoft.Update.Session
$session.ClientApplicationID = 'TR Tweaks'
$searcher = $session.CreateUpdateSearcher()
$searcher.Online = $true
$filter = "IsInstalled=0 and IsHidden=0 and Type='Driver'"
$request = $null
if ($env:CACHEVOID_INPUT) {
    $request = ConvertFrom-Json -InputObject $env:CACHEVOID_INPUT
    $key = [guid]::ParseExact($request.id,'D').ToString('D')
    $revision = [int]$request.rev
    $filter += " and UpdateID='$key' and RevisionNumber=$revision"
}
$found = $searcher.Search($filter)
if ([int]$found.ResultCode -ne 2) { throw 'Windows Update incompleto' }
$offers = @()
$chosen = $null
foreach ($u in $found.Updates) {
    $class = ([string]$u.DriverClass).ToUpperInvariant()
    if ($class -notin 'SYSTEM','PROCESSOR','DISPLAY','NET','BLUETOOTH','MEDIA','USB','SCSIADAPTER','HDC') { continue }
    if ($u.IsBeta -or $u.InstallationBehavior.CanRequestUserInput -or !$u.DriverHardwareID) { continue }
    $offers += @{
        id=$u.Identity.UpdateID; rev=[int]$u.Identity.RevisionNumber
        title=$u.Title; class=$class; hw=[string]$u.DriverHardwareID
        provider=[string]$u.DriverProvider; size=[uint64]$u.MaxDownloadSize
        eula=[bool]$u.EulaAccepted
    }
    $chosen = $u
}
if (!$request) {
    ConvertTo-Json -InputObject $offers -Depth 4 -Compress
    return
}
if ($offers.Count -ne 1 -or $chosen.Identity.UpdateID -ne $key -or $chosen.Identity.RevisionNumber -ne $revision -or
    $chosen.DriverClass -ne $request.class -or $chosen.DriverHardwareID -ne $request.hw -or $chosen.Title -ne $request.title -or [string]$chosen.DriverProvider -ne $request.provider -or [uint64]$chosen.MaxDownloadSize -ne $request.size) {
    throw 'Oferta alterada. Pesquise novamente.'
}
if (!$chosen.EulaAccepted) { throw 'Licença pendente. Use o Windows Update.' }
