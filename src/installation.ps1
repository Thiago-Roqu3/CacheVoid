$config = ConvertFrom-Json -InputObject $env:CACHEVOID_INPUT
$name = $config.name
$dest = $config.dest
$dir = [IO.Path]::GetDirectoryName($dest)
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
$link = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
$command = '"' + $dest + '" --uninstall'
$old = Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue
if ($config.pid) {
    try {
        $parent = Get-Process -Id $config.pid -ErrorAction SilentlyContinue
        if ($parent) { [void]$parent.WaitForExit(5000) }
        if ($old.UninstallString -ne $command) { throw 'Registro de instalação inválido.' }
        if (Get-Process -Name CacheVoid -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $dest }) {
            throw 'Feche o CacheVoid pela bandeja e tente novamente.'
        }
        [IO.File]::Delete($dest)
        if ([IO.File]::Exists($link)) {
            $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
            if ([IO.Path]::GetFullPath($shortcut.TargetPath) -eq [IO.Path]::GetFullPath($dest)) { [IO.File]::Delete($link) }
        }
        Remove-Item -LiteralPath $key -ErrorAction Stop
        if (![IO.Directory]::EnumerateFileSystemEntries($dir).GetEnumerator().MoveNext()) {
            [IO.Directory]::Delete($dir, $false)
        }
    } catch {
        if ($config.test) { throw }
        (New-Object -ComObject WScript.Shell).Popup($_.Exception.Message,0,$name,16) | Out-Null
        exit 1
    }
    return
}
if ($old -and $old.UninstallString -ne $command) { throw 'Registro de instalação em conflito.' }
[void][IO.Directory]::CreateDirectory($dir)
if ($config.source -ne $dest) {
    $exists = [IO.File]::Exists($dest)
    if (!$exists -or ($old -and ([version]$config.version -gt [version]$old.DisplayVersion))) {
        $tmp = Join-Path $dir ([guid]::NewGuid().ToString() + '.part')
        try {
            [IO.File]::Copy($config.source,$tmp,$false)
            if ($exists) {
                $backup = Join-Path $dir ("CacheVoid.v" + ([version]$old.DisplayVersion).ToString() + ".bak")
                if ([IO.File]::Exists($backup)) { throw "Backup já existente." }
                [IO.File]::Replace($tmp,$dest,$backup)
            } else {
                [IO.File]::Move($tmp,$dest)
            }
        } finally { [IO.File]::Delete($tmp) }
    } elseif (!$old -and (Get-FileHash -LiteralPath $dest).Hash -ne (Get-FileHash -LiteralPath $config.source).Hash) {
        throw 'Já existe outro arquivo na pasta de instalação.'
    } elseif ($old) {
        return
    }
}
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -and [IO.Path]::GetFullPath($shortcut.TargetPath) -ne [IO.Path]::GetFullPath($dest)) { throw 'Atalho já existente.' }
$shortcut.TargetPath = $dest
$shortcut.WorkingDirectory = $dir
$shortcut.Save()
if (!$old) { New-Item -Path $key -Force | Out-Null }
$fields = @{
    UninstallString=$command
    DisplayName=$name
    DisplayIcon='"' + $dest + '",0'
    Publisher='Thiago-Roqu3'
    InstallLocation=$dir
}
foreach ($field in $fields.GetEnumerator()) {
    New-ItemProperty -LiteralPath $key -Name $field.Key -Value $field.Value -PropertyType String -Force | Out-Null
}
foreach ($field in 'NoModify','NoRepair','EstimatedSize') {
    $value = if ($field -eq 'EstimatedSize') { [math]::Ceiling((Get-Item -LiteralPath $dest).Length / 1KB) } else { 1 }
    New-ItemProperty -LiteralPath $key -Name $field -Value $value -PropertyType DWord -Force | Out-Null
}
New-ItemProperty -LiteralPath $key -Name DisplayVersion -Value $config.version -PropertyType String -Force | Out-Null
