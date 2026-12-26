# Only modify an existing, approved source after checking it against the preview.
$entry = ConvertFrom-Json -InputObject $env:CACHEVOID_INPUT
if ($entry.source -notin 'Run','Run32','StartupFolder' -or $entry.scope -notin 'HKCU','HKLM') { throw 'Invalid source' }
Read-Applications
$matchesFound = @($rows | Where-Object {
    $_.editable -and $_.scope -ceq $entry.scope -and $_.source -ceq $entry.source -and
    $_.name -ceq $entry.name -and $_.detail -ceq $entry.detail -and $_.state -ceq $entry.state
})
if ($matchesFound.Count -ne 1) { throw 'Stale entry' }
$target = $matchesFound[0]
$root = if ($target.scope -eq 'HKCU') { $user } else { $machine }
$key = $root.CreateSubKey("$approved\$($target.source)")
try {
    $bytes = [byte[]]::new(12)
    if ($target.state -eq 'On') {
        $bytes[0] = 3
        [BitConverter]::GetBytes([DateTime]::UtcNow.ToFileTimeUtc()).CopyTo($bytes, 4)
    } else {
        $bytes[0] = 2
    }
    $key.SetValue($target.name, $bytes, [Microsoft.Win32.RegistryValueKind]::Binary)
    if ([BitConverter]::ToString($key.GetValue($target.name)) -ne [BitConverter]::ToString($bytes)) { throw 'Write failed' }
} finally { $key.Close() }
