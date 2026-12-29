[CmdletBinding(DefaultParameterSetName='Signed')]
param(
 [Parameter(Mandatory,ParameterSetName='Portable')][switch]$Portable,
 [Parameter(Mandatory,ParameterSetName='Preview')][switch]$Preview,
 [Parameter(Mandatory,ParameterSetName='Signed')][ValidatePattern('^[A-Fa-f0-9]{40}$')][string]$Thumbprint,
 [Parameter(ParameterSetName='Signed')][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$NextSigner
)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
$oldPin=$env:TRTWEAKS_SIGNER_SHA256
$oldRepo=$env:TRTWEAKS_RELEASE_REPO
try {
 $signed=$PSCmdlet.ParameterSetName -eq 'Signed'
 $env:TRTWEAKS_RELEASE_REPO=$null
 $env:TRTWEAKS_SIGNER_SHA256=$null
 $commit=git rev-parse HEAD
 if ($LASTEXITCODE) { throw 'git rev-parse' }
 $dirty=git status --porcelain
 if ($LASTEXITCODE -or (!$Preview -and $dirty)) { throw 'Commit changes before release packaging' }
 $kind=if ($Portable) {'Portable'} else {'preview'}
 if ($signed) {
    $env:TRTWEAKS_RELEASE_REPO='Thiago-Roqu3/TR-Tweaks'
    $kind='Windows'
    $cert=Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint"
    if (!$cert.HasPrivateKey -or !$cert.Verify()) { throw 'Trusted code signing certificate required' }
    $pin=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($cert.RawData)).Replace('-','')
    $env:TRTWEAKS_SIGNER_SHA256=$pin
    if ($NextSigner) { $env:TRTWEAKS_SIGNER_SHA256+=",$NextSigner" }
    $kits=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
    $tool=Get-ChildItem "$kits\*\x64\signtool.exe" | Sort-Object FullName | Select-Object -Last 1
    if (!$tool) { throw 'Windows SDK required' }
 }
 & .\build-release.ps1
 $meta=cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
 if ($LASTEXITCODE) { throw 'metadata' }
 $version=$meta.packages[0].version
 $name="TRTweaks-$version-$kind"
 $out=Join-Path $PSScriptRoot "dist\$name"
 $work=New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot "target\package-$([guid]::NewGuid())") -Force
 $stage=New-Item -ItemType Directory -Path "$work\stage"
 $result=New-Item -ItemType Directory -Path "$work\result"
 $exe="$result\TRTweaks.exe"
 Copy-Item "$($meta.target_directory)\release\trtweaks.exe" $exe
 if ((Get-Item $exe).VersionInfo.ProductVersion -ne $version) { throw 'Wrong version' }
 if ($signed) {
    & $tool.FullName sign /sha1 $Thumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $exe
    if ($LASTEXITCODE) { throw 'Signature failed' }
    & $tool.FullName verify /pa /all /v $exe
    if ($LASTEXITCODE) { throw 'Invalid signature' }
    $sig=Get-AuthenticodeSignature $exe
    if ($sig.Status -ne 'Valid' -or !$sig.TimeStamperCertificate -or $sig.SignerCertificate.Thumbprint -ne $Thumbprint) { throw 'Wrong signer or timestamp' }
 }
 $files=@('TRTweaks.exe','README.md','CHANGELOG.md','COBERTURA.md','SECURITY.md','CONTRIBUTING.md','images/TR.png','images/gpu-quadros.png','docs/gpu-jogos.md','images/apps.png','images/apps-privacidade.png','docs/apps-privacidade.md','docs/desempenho-jogos.md','docs/protecao-e-desempenho.md','docs/historico-previas.md','vendor/amd-adlx/LICENSE','vendor/igcl/LICENSE','BUILD.txt')
 Copy-Item $exe "$stage\TRTweaks.exe"
 foreach ($file in $files[1..($files.Count-2)]) {
    New-Item -ItemType Directory -Force -Path (Split-Path "$stage\$file") | Out-Null
    Copy-Item -LiteralPath $file -Destination "$stage\$file"
 }
 "commit=$commit","dirty=$([bool]$dirty)","version=$version","channel=$kind","signers=$env:TRTWEAKS_SIGNER_SHA256" | Set-Content "$stage\BUILD.txt" -Encoding ascii
 $zip="$result\$name-x64.zip"
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 [IO.Compression.ZipFile]::CreateFromDirectory($stage.FullName,$zip)
 $archive=[IO.Compression.ZipFile]::OpenRead($zip)
 try {
    $names=@($archive.Entries | ForEach-Object { $_.FullName.Replace('\','/') })
    if ((Compare-Object $files $names -CaseSensitive) -or $names.Count -ne $files.Count) { throw 'Unexpected ZIP contents' }
    foreach ($entry in $archive.Entries) {
        $stream=$entry.Open()
        try { $hash=(Get-FileHash -InputStream $stream -Algorithm SHA512).Hash } finally { $stream.Dispose() }
        if ($hash -ne (Get-FileHash "$stage\$($entry.FullName)" -Algorithm SHA512).Hash) { throw 'ZIP hash mismatch' }
    }
 } finally { $archive.Dispose() }
 $manifest="$result\SHA512.txt"
 Get-FileHash -Algorithm SHA512 -LiteralPath $exe,$zip | ForEach-Object { "$($_.Hash)  $(Split-Path $_.Path -Leaf)" } | Set-Content $manifest -Encoding ascii
 if ($signed) {
    Add-Type -AssemblyName System.Security
    $payload=[byte[]]([Text.Encoding]::ASCII.GetBytes("TRTweaks Windows x64 $version"+[char]10)+[IO.File]::ReadAllBytes($manifest))
    $cms=[Security.Cryptography.Pkcs.SignedCms]::new([Security.Cryptography.Pkcs.ContentInfo]::new($payload),$true)
    $signer=[Security.Cryptography.Pkcs.CmsSigner]::new($cert)
    $signer.IncludeOption='EndCertOnly'
    $signer.DigestAlgorithm=[Security.Cryptography.Oid]::new('2.16.840.1.101.3.4.2.1')
    $cms.ComputeSignature($signer)
    $cms.CheckSignature($true)
    $signaturePath="$result\SHA512.p7s"
    [IO.File]::WriteAllBytes($signaturePath,$cms.Encode())
    # Apply the same detached signature and size requirements as the Windows client.
    $signedBytes=[IO.File]::ReadAllBytes($signaturePath)
    if ($signedBytes.Length -gt 16384) { throw 'Signature exceeds the update client limit' }
    $check=[Security.Cryptography.Pkcs.SignedCms]::new([Security.Cryptography.Pkcs.ContentInfo]::new($payload),$true)
    $check.Decode($signedBytes)
    if (!$check.Detached -or $check.SignerInfos.Count -ne 1 -or
        $check.SignerInfos[0].Certificate.Thumbprint -ne $cert.Thumbprint -or
        $check.SignerInfos[0].DigestAlgorithm.Value -ne '2.16.840.1.101.3.4.2.1') {
        throw 'Unexpected release signer or signature format'
    }
    $check.CheckSignature($true)
 }
 if (!$Preview) {
    if ((git rev-parse HEAD) -ne $commit -or $LASTEXITCODE) { throw 'Commit changed during packaging' }
    $pending=git status --porcelain
    if ($LASTEXITCODE -or $pending) { throw 'Working tree changed during packaging' }
 }
 if ($Portable) {
    # Older update clients match TRTweaks.exe exactly. Use a versioned asset
    # for manual downloads. The copy inside the ZIP keeps the original name.
    $portableName="TRTweaks-$version-x64.exe"
    $direct=Join-Path $result.FullName $portableName
    Move-Item -LiteralPath $exe -Destination $direct
    $hash=(Get-FileHash -LiteralPath $direct -Algorithm SHA512).Hash
    if ((Get-Content -LiteralPath $manifest) -notcontains "$hash  TRTweaks.exe") {throw 'Portable hash mismatch'}
    Add-Content -LiteralPath $manifest -Value "$hash  $portableName" -Encoding ascii
 }
 if (Test-Path -LiteralPath $out) { $out+="-$([guid]::NewGuid())" }
 New-Item -ItemType Directory -Path (Split-Path $out) -Force | Out-Null
 Move-Item -LiteralPath $result.FullName -Destination $out
 Write-Host $out
} finally {
 $env:TRTWEAKS_SIGNER_SHA256=$oldPin
 $env:TRTWEAKS_RELEASE_REPO=$oldRepo
 Pop-Location
}
