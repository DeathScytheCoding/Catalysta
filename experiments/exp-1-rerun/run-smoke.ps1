# Remediation smoke runs (B-015, D-081; not scored): Arms A and C once each on
# t3-guard-breakdown and ledgerly, with EXP-1's caps, so at most 3 h 50 min of
# model time, into Catalysta-pilot\out-rerun-smoke. Both subjects are used up
# for scoring, so nothing the re-run needs is spent.
#
# Build the runner first, from the repository root (nothing else running):
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-smoke.ps1 -Build
#
# Check the launcher on the scripted mock (no model server needed), then run:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-smoke.ps1 -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-smoke.ps1
#
# The same command resumes after an interruption: runs with a record are kept.
param([switch]$Build, [switch]$DryRun)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$bin = Join-Path $pilot 'bin-rerun-smoke'
$exe = Join-Path $bin 'catalysta-exp.exe'
$out = Join-Path $pilot ($(if ($DryRun) { 'out-rerun-smoke-dry' } else { 'out-rerun-smoke' }))
$copies = Join-Path $pilot 'copies'
$plan = Join-Path $PSScriptRoot 'smoke.json'
if ($Build) {
    Push-Location $repo
    try {
        cargo build --release -p catalysta-exp -p catalysta-mock
        if ($LASTEXITCODE -ne 0) { throw "the build failed with code $LASTEXITCODE" }
        New-Item -ItemType Directory -Force $bin | Out-Null
        Copy-Item target\release\catalysta-exp.exe, target\release\catalysta-mock.exe $bin -Force
        git rev-parse HEAD | Set-Content (Join-Path $bin 'commit.txt')
    } finally {
        Pop-Location
    }
    Write-Host "Runner built into $bin"
    exit 0
}
if (-not (Test-Path $exe)) { throw "missing runner $exe; run this script with -Build first" }
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
$runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`""
if ($DryRun) {
    if (Test-Path $out) { throw "$out already exists; move it away first" }
    $runArgs += " --dry-run --mock `"$(Join-Path $bin 'catalysta-mock.exe')`""
} else {
    try {
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
    } catch {
        throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
    }
}
$stamp = Get-Date -Format 'yyyyMMdd-HHmm'
$log = "$out-$stamp"
# Start-Process with file redirection, never `2> file` (K-035).
$proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
    -RedirectStandardError "$log.log" -RedirectStandardOutput "$log.out.log" -WindowStyle Hidden -PassThru
$null = $proc.Handle  # keep the handle, so ExitCode is known after it exits
Write-Host "Smoke runs started (pid $($proc.Id)); log: $log.log"
if ($DryRun) {
    $proc.WaitForExit()
    Write-Host "Dry run exited with code $($proc.ExitCode)"
    exit $proc.ExitCode
}
Start-Sleep -Seconds 3
& (Join-Path $repo 'experiments\exp-1\watch-progress.ps1') -Out $out
