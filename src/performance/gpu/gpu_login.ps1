# Per-user, normal interactive launch. Elevation remains a separate user decision.
$config = ConvertFrom-Json -InputObject $env:TRTWEAKS_INPUT
$enabled = $config.enabled
$command = $config.command
if ($enabled -isnot [bool] -or $command -isnot [string] -or $command -notmatch '^"[^"]+" --gpu-profiles$') {
    throw 'Configuração de inicialização inválida.'
}
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$name = 'TR Tweaks GPU'
$current = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).$name
if ($current -and $current -ne $command -and $current -notmatch '^"[^"]+\\TRTweaks\.exe" --gpu-profiles$') {
    throw 'Entrada de inicialização em conflito.'
}
if ($enabled) {
    if (!(Test-Path -LiteralPath $key)) { New-Item -Path $key -Force | Out-Null }
    New-ItemProperty -LiteralPath $key -Name $name -PropertyType String -Value $command -Force | Out-Null
} elseif ($current) {
    Remove-ItemProperty -LiteralPath $key -Name $name
}

$actual = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).$name
if (($enabled -and $actual -ne $command) -or (!$enabled -and $actual)) {
    throw 'Não foi possível confirmar a entrada de inicialização do TR Tweaks.'
}
