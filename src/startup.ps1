# The caller sets ErrorActionPreference to Stop. Each source can fail independently.
$cv = 'Software\Microsoft\Windows\CurrentVersion'
$approved = "$cv\Explorer\StartupApproved"
$user = [Microsoft.Win32.Registry]::CurrentUser
$machine = [Microsoft.Win32.Registry]::LocalMachine
$rows = [Collections.Generic.List[object]]::new()
$partial = $false

function Add-Entry($source, $name, $detail, $state, $scope = '', $editable = $false) {
    $rows.Add(@{
        source = $source
        name = [string]$name
        detail = [string]$detail
        state = $state
        scope = $scope
        editable = $editable
    })
}

function Add-Application($source, $name, $detail) {
    $key = $root.OpenSubKey("$approved\$source")
    $value = $null
    if ($key) {
        try { $value = $key.GetValue($name) } finally { $key.Close() }
    }
    $state = 'Unknown'
    $editable = $false
    if ($null -eq $value) {
        $state = 'On'
        $editable = $true
    } elseif ($value -is [byte[]] -and $value.Length -eq 12) {
        $flag = [BitConverter]::ToUInt32($value, 0)
        if ($flag -in 2,6) { $state = 'On' }
        if ($flag -in 3,7) { $state = 'Off' }
        $editable = $flag -in 2,3
    }
    if ($editable) {
        try {
            $probe = $root.OpenSubKey("$approved\$source", $true)
            if (!$probe) {
                $probe = $root.OpenSubKey($approved, $true)
            }
            $editable = $null -ne $probe
            if ($probe) { $probe.Close() }
        } catch { $editable = $false }
    }
    Add-Entry $source $name $detail $state $scope $editable
}

function Read-RunKey($source, $path) {
    $key = $root.OpenSubKey($path)
    if (!$key) { return }
    try {
        foreach ($name in $key.GetValueNames()) {
            $detail = $key.GetValue($name, $null, 'DoNotExpandEnvironmentNames')
            if ($source -in 'Run','Run32' -and $detail -is [string] -and $name) {
                Add-Application $source $name $detail
            } else {
                Add-Entry $source $name $detail 'On' $scope
            }
        }
    } finally { $key.Close() }
}

function Read-Folder {
    $folder = if ($scope -eq 'HKCU') { 'Startup' } else { 'CommonStartup' }
    $path = [Environment]::GetFolderPath($folder)
    if (!$path) { return }
    foreach ($file in [IO.Directory]::EnumerateFiles($path)) {
        $name = [IO.Path]::GetFileName($file)
        if ($name -ne 'desktop.ini') { Add-Application 'StartupFolder' $name $file }
    }
}

function Read-Applications {
    foreach ($scope in 'HKCU','HKLM') {
        $root = if ($scope -eq 'HKCU') { $user } else { $machine }
        try { Read-RunKey 'Run' "$cv\Run" } catch { $script:partial = $true }
        if ($scope -eq 'HKLM' -and [Environment]::Is64BitOperatingSystem) {
            try { Read-RunKey 'Run32' "Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run" } catch { $script:partial = $true }
        }
        try { Read-Folder } catch { $script:partial = $true }
    }
}

function Read-Packages {
    # AppX InstallLocation can block indefinitely on some Windows installations.
    $model = 'Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel'
    $repository = $user.OpenSubKey("$model\Repository\Packages")
    if (!$repository) { throw 'Package repository unavailable' }
    $packages = $repository.GetSubKeyNames()
    $repository.Close()
    foreach ($pkg in $packages) {
        try {
            $parts = $pkg.Split('_')
            if ($parts.Count -lt 5) { continue }
            $key = $user.OpenSubKey("$model\Repository\Packages\$pkg")
            try { $folder = $key.GetValue('PackageRootFolder') } finally { $key.Close() }
            if (!$folder) { continue }
            if ($folder -notmatch '^[a-z]:\\' -or [IO.DriveInfo]::new($folder.Substring(0,3)).DriveType -ne 'Fixed') {
                $script:partial = $true
                continue
            }
            $manifest = [IO.FileInfo]::new([IO.Path]::Combine($folder,'AppxManifest.xml'))
            if (!$manifest.Exists) { continue }
            if ($manifest.Length -gt 8MB) { $script:partial = $true; continue }
            $stream = $manifest.OpenRead()
            try {
                if ($stream.Length -gt 8MB) { $script:partial = $true; continue }
                $settings = [Xml.XmlReaderSettings]::new()
                $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
                $settings.XmlResolver = $null
                $settings.MaxCharactersInDocument = 8MB
                $reader = [Xml.XmlReader]::Create($stream, $settings)
                try {
                    $xml = [xml]::new()
                    $xml.XmlResolver = $null
                    $xml.Load($reader)
                } finally { $reader.Dispose() }
            } finally { $stream.Dispose() }
            foreach ($task in $xml.SelectNodes("//*[local-name()='Extension' and @Category='windows.startupTask']/*[local-name()='StartupTask']")) {
                $id = $task.GetAttribute('TaskId')
                $family = $parts[0] + '_' + $parts[-1]
                $path = "$model\SystemAppData\$family\$id"
                $key = $user.OpenSubKey($path)
                $value = $null
                if ($key) {
                    try { $value = $key.GetValue('State') } finally { $key.Close() }
                }
                $state = 'Unknown'
                if ($value -in 0,1,3) { $state = 'Off' }
                if ($value -in 2,4) { $state = 'On' }
                Add-Entry 'Package' $parts[0] "$family / $id" $state 'HKCU'
            }
        } catch { $script:partial = $true }
    }
}
