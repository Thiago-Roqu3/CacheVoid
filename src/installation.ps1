$config = ConvertFrom-Json -InputObject $env:TRTWEAKS_INPUT
$name = $config.name
$display = $name
$dest = $config.dest
$dir = [IO.Path]::GetDirectoryName($dest)
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
$link = Join-Path ([Environment]::GetFolderPath('Programs')) "$display.lnk"
$command = '"' + $dest + '" --uninstall'
$old = Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue
if ($config.pid) {
    try {
        $parent = Get-Process -Id $config.pid -ErrorAction SilentlyContinue
        if ($parent) { [void]$parent.WaitForExit(5000) }
        if ($old.UninstallString -ne $command) { throw 'Registro de instalação inválido.' }
        if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($dest)) -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $dest }) {
            throw 'Feche o TR Tweaks pela bandeja e tente novamente.'
        }
        $run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
        if ((Get-ItemProperty -LiteralPath $run -ErrorAction SilentlyContinue).'TR Tweaks GPU' -eq ('"'+$dest+'" --gpu-profiles')) {
            Remove-ItemProperty -LiteralPath $run -Name 'TR Tweaks GPU'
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
        (New-Object -ComObject WScript.Shell).Popup($_.Exception.Message,0,$display,16) | Out-Null
        exit 1
    }
    return
}
if ($old -and $old.UninstallString -ne $command) { throw 'Registro de instalação em conflito.' }
$legacy=$config.legacy
if ($legacy) {
    $legacyKey="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$($config.legacyName)"
    $previous=Get-ItemProperty -LiteralPath $legacyKey -ErrorAction Stop
    $legacyDir=[IO.Path]::GetDirectoryName($legacy)
    if ($previous.UninstallString -ne ('"'+$legacy+'" --uninstall') -or $previous.Publisher -ne 'Thiago-Roqu3' -or
        $previous.InstallLocation -ne $legacyDir -or $legacy -eq $dest -or
        ((Get-Item -LiteralPath $legacyDir).Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        ((Get-Item -LiteralPath $legacy).Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw 'Instalação anterior não reconhecida.'}
    if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($legacy)) -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $legacy }) {
        throw 'Feche a versão anterior pela bandeja antes de continuar.'
    }
}
if ([IO.Directory]::Exists($dir) -and ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Pasta de instalação inválida.' }
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath) {
    $target = [IO.Path]::GetFullPath($shortcut.TargetPath)
    if ($target -ne [IO.Path]::GetFullPath($dest) -and (!$legacy -or $target -ne [IO.Path]::GetFullPath($legacy))) { throw 'Atalho já existente.' }
}
[void][IO.Directory]::CreateDirectory($dir)
if ($config.source -ne $dest) {
    $exists = [IO.File]::Exists($dest)
    if (!$exists -or ($old -and ([version]$config.version -gt [version]$old.DisplayVersion))) {
        $tmp = Join-Path $dir ([guid]::NewGuid().ToString() + '.part')
        try {
            [IO.File]::Copy($config.source,$tmp,$false)
            if ($exists) {
                $backup = Join-Path $dir ("TRTweaks.v" + ([version]$old.DisplayVersion).ToString() + ".bak")
                if ([IO.File]::Exists($backup)) { throw "Backup já existente." }
                [IO.File]::Replace($tmp,$dest,$backup)
            } else {
                [IO.File]::Move($tmp,$dest)
            }
        } finally { [IO.File]::Delete($tmp) }
    } elseif (!$old -and (Get-FileHash -Algorithm SHA512 -LiteralPath $dest).Hash -ne (Get-FileHash -Algorithm SHA512 -LiteralPath $config.source).Hash) {
        throw 'Já existe outro arquivo na pasta de instalação.'
    } elseif ($old -and [version]$config.version -lt [version]$old.DisplayVersion) {
        throw 'Já existe uma versão mais recente.'
    }
}
if ($config.source -ne $dest -and (Get-FileHash -Algorithm SHA512 -LiteralPath $dest).Hash -ne (Get-FileHash -Algorithm SHA512 -LiteralPath $config.source).Hash) { throw 'Instalação divergente.' }
$shortcut.Arguments = ''
$shortcut.IconLocation = $dest + ',0'
$shortcut.TargetPath = $dest
$shortcut.WorkingDirectory = $dir
$shortcut.Save()
if (!$old) { New-Item -Path $key -Force | Out-Null }
$fields = @{
    UninstallString=$command
    DisplayName=$display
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
if ($legacy) {
    $previousLink = Join-Path ([Environment]::GetFolderPath('Programs')) "$($config.legacyName).lnk"
    if ($previousLink -ne $link -and [IO.File]::Exists($previousLink)) {
        $prior = (New-Object -ComObject WScript.Shell).CreateShortcut($previousLink)
        if ($prior.TargetPath -and [IO.Path]::GetFullPath($prior.TargetPath) -eq [IO.Path]::GetFullPath($legacy)) { [IO.File]::Delete($previousLink) }
    }
    $runKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $startup=Get-ItemProperty -LiteralPath $runKey -ErrorAction SilentlyContinue
    if ($startup) {
        $entry=$startup.($config.legacyName)
        if ($entry -in @(('"'+$legacy+'" --tray'),('"'+$legacy+'"')) -and !$startup.$name) {
            $argsText=if ($entry.EndsWith(' --tray')) {' --tray'} else {''}
            New-ItemProperty -LiteralPath $runKey -Name $name -Value ('"'+$dest+'"'+$argsText) -PropertyType String -ErrorAction Stop | Out-Null
            Remove-ItemProperty -LiteralPath $runKey -Name $config.legacyName -ErrorAction Stop
        }
    }
    $archive=Join-Path $dir ('TRTweaks.previous-'+[guid]::NewGuid().ToString('N')+'.bak')
    [IO.File]::Move($legacy,$archive)
    try { Remove-Item -LiteralPath $legacyKey -ErrorAction Stop }
    catch { [IO.File]::Move($archive,$legacy); throw }
}
