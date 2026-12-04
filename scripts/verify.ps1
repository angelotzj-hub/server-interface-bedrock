$ErrorActionPreference = 'Continue'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$checks = @(
    @{ Name = 'cargo fmt --check'; Run = { cargo fmt --manifest-path .\src-tauri\Cargo.toml -- --check } },
    @{ Name = 'cargo check'; Run = { cargo check --manifest-path .\src-tauri\Cargo.toml } },
    @{ Name = 'cargo test --lib'; Run = { cargo test --manifest-path .\src-tauri\Cargo.toml --lib } },
    @{ Name = 'npm run build'; Run = { npm run build } }
)

$results = @()
foreach ($check in $checks) {
    Write-Host "`n=== $($check.Name) ===" -ForegroundColor Cyan
    & $check.Run
    $exitCode = $LASTEXITCODE
    if ($null -eq $exitCode) { $exitCode = 0 }
    $results += [PSCustomObject]@{ Name = $check.Name; ExitCode = $exitCode }
}

Write-Host "`n=== Resumen de verificaciones ===" -ForegroundColor Cyan
$results | ForEach-Object {
    $state = if ($_.ExitCode -eq 0) { 'OK' } else { "FALLO ($($_.ExitCode))" }
    Write-Host ("{0}: {1}" -f $_.Name, $state)
}

if (($results | Where-Object { $_.ExitCode -ne 0 }).Count -gt 0) {
    exit 1
}
exit 0
