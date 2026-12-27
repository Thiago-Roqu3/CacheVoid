# Use the same path mapping for local builds and Windows CI.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$original = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $settings = Get-Content -LiteralPath .cargo/config.toml | Where-Object { $_ -match '^rustflags = ' }
    $flags = ConvertFrom-Json -InputObject ($settings -replace '^rustflags = ', '')
    if ($flags -notcontains 'control-flow-guard=yes') { throw 'CFG' }
    $metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'cargo metadata' }
    $cargoDirectory = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $sysroot = rustc --print sysroot
    if ($LASTEXITCODE) { throw 'rustc --print sysroot' }
    $flags += "--remap-path-prefix=$env:USERPROFILE=/user"
    $flags += "--remap-path-prefix=$PSScriptRoot=/app"
    $flags += "--remap-path-prefix=$($metadata.target_directory)=/build"
    $flags += "--remap-path-prefix=$cargoDirectory=/cargo"
    $flags += "--remap-path-prefix=$sysroot=/rust"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked --quiet
    if ($LASTEXITCODE) { throw 'cargo build' }
    $exe = Join-Path $metadata.target_directory 'release\trtweaks.exe'
    $data = [IO.File]::ReadAllBytes($exe)
    $pe = [BitConverter]::ToInt32($data,60)
    $protections = [BitConverter]::ToUInt16($data, $pe+94)
    if (($protections -band 0x4160) -ne 0x4160) { throw 'CFG / high entropy ASLR / DEP' }
    $text = [Text.Encoding]::UTF8.GetString($data)
    foreach ($location in @($env:USERPROFILE,$PSScriptRoot,$cargoDirectory,$sysroot,$metadata.target_directory)) {
        if ($location -and $text.Contains($location)) { throw 'Local path found in executable' }
    }
    Get-FileHash -LiteralPath $exe -Algorithm SHA512
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $original
    Pop-Location
}
