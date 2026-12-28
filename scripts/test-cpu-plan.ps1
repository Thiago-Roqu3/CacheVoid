# Opt-in integration test. Build before temporarily activating a private copy.
[CmdletBinding()]
param([switch]$Release)
$ErrorActionPreference='Stop'
$power=Join-Path ([Environment]::SystemDirectory) 'powercfg.exe'
function Invoke-PlanCommand {
    $lines=& $power @args
    if ($LASTEXITCODE) {throw "powercfg $args failed ($LASTEXITCODE) $lines"}
    $lines -join [Environment]::NewLine
}
function Get-ActivePlanId {
    $text=Invoke-PlanCommand /getactivescheme
    if ($text -notmatch '[0-9a-fA-F]{8}-(?:[0-9a-fA-F]{4}-){3}[0-9a-fA-F]{12}') {throw $text}
    ([guid]$Matches[0]).ToString()
}
Push-Location (Split-Path $PSScriptRoot -Parent)
$oldId=$env:TRTWEAKS_TEST_AC_SCHEME
$oldOrigin=$env:TRTWEAKS_TEST_AC_ORIGINAL
try {
    $test='performance::advanced::live_ac::temporary_ac_roundtrip'
    $options=@('test','--locked','--quiet')
    if ($Release) {$options+='--release'}
    $found=cargo @options $test -- --ignored --exact --list
    if ($LASTEXITCODE -or $found -notcontains "$($test): test") {throw "Missing test $test"}
    $original=Get-ActivePlanId
    $snapshot=Invoke-PlanCommand /qh $original
    $existing=Invoke-PlanCommand /list
    $copy=[guid]::NewGuid().ToString()
    if ($existing.Contains($copy)) {throw 'Unexpected scheme collision'}
    Write-Host "Original $original / temporary $copy"
    Invoke-PlanCommand /duplicatescheme $original $copy | Out-Null
    try {
        Invoke-PlanCommand /changename $copy 'TR Tweaks - temporary AC test' | Out-Null
        # A custom scheme may have minimum=100. Only the disposable copy gets this baseline.
        Invoke-PlanCommand /setacvalueindex $copy SUB_PROCESSOR PROCTHROTTLEMIN 20 | Out-Null
        Invoke-PlanCommand /setacvalueindex $copy SUB_PROCESSOR PERFAUTONOMOUS 1 | Out-Null
        Invoke-PlanCommand /setacvalueindex $copy SUB_PROCESSOR PERFEPP 45 | Out-Null
        Invoke-PlanCommand /setacvalueindex $copy SUB_PROCESSOR PROCTHROTTLEMAX 90 | Out-Null
        Invoke-PlanCommand /setacvalueindex $copy SUB_PROCESSOR PERFBOOSTMODE 0 | Out-Null
        if ((Get-ActivePlanId) -ne $original) {throw 'Active plan changed during preparation'}
        $env:TRTWEAKS_TEST_AC_SCHEME=$copy
        $env:TRTWEAKS_TEST_AC_ORIGINAL=$original
        Invoke-PlanCommand /setactive $copy | Out-Null
        if ((Get-ActivePlanId) -ne $copy) {throw 'Copy not active'}
        $baseline=Invoke-PlanCommand /qh $copy
        $result=cargo @options --offline $test -- --ignored --exact --nocapture --test-threads=1
        $result | Write-Host
        if ($LASTEXITCODE -or ($result -match 'DPAPI backup verified and closed').Count -ne 2) {throw 'Integration test failed'}
        if ((Get-ActivePlanId) -ne $copy -or (Invoke-PlanCommand /qh $copy) -cne $baseline) {
            throw 'Test copy did not return to its initial state'
        }
        Write-Host 'All exposed settings restored on test copy'
    } finally {
        if ((Get-ActivePlanId) -eq $copy) { Invoke-PlanCommand /setactive $original | Out-Null }
        if ((Get-ActivePlanId) -eq $copy) {throw "Copy still active, restore $original"}
        Invoke-PlanCommand /delete $copy | Out-Null
        if ((Get-ActivePlanId) -ne $original -or (Invoke-PlanCommand /qh $original) -cne $snapshot -or
            (Invoke-PlanCommand /list) -cne $existing) {throw 'Check original plan or scheme list'}
        Write-Host 'Original active plan, full configuration and scheme list verified'
    }
} finally {
    $env:TRTWEAKS_TEST_AC_SCHEME=$oldId
    $env:TRTWEAKS_TEST_AC_ORIGINAL=$oldOrigin
    Pop-Location
}
