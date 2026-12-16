# Live smoke of Arm C (S7-08, not scored): ledgerly once at 32k, 80 steps and
# 45 min, as the A/B/D smoke ran in Sprint 6 (smoke-abd-2.json), to check
# segmentation, folding, and the ladder's fold actions on the real model
# before the freeze amendment. About 45 min of model time, into
# Catalysta-pilot\out-smoke-c, from the runner frozen in bin-smoke-c.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-smoke-c.ps1
#
# -DryRun runs the same background path against the scripted mock instead
# (no model server needed) into out-smoke-c-dry, to check the launcher first.
param([switch]$DryRun)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$bin = Join-Path $pilot 'bin-smoke-c'
$exe = Join-Path $bin 'catalysta-exp.exe'
$out = Join-Path $pilot ($(if ($DryRun) { 'out-smoke-c-dry' } else { 'out-smoke-c' }))
$copies = Join-Path $pilot 'copies'
$plan = Join-Path $PSScriptRoot 'smoke-c.json'
if (-not (Test-Path $exe)) { throw "missing runner $exe" }
if (Test-Path $out) { throw "$out already exists; move it away first" }
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
$runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`""
if ($DryRun) {
    $runArgs += " --dry-run --mock `"$(Join-Path $bin 'catalysta-mock.exe')`""
} else {
    try {
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
    } catch {
        throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
    }
}
# Start-Process with file redirection, never `2> file` (K-035).
$proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
    -RedirectStandardError "$out.log" -RedirectStandardOutput "$out.out.log" -WindowStyle Hidden -PassThru
$null = $proc.Handle  # keep the handle, so ExitCode is known after it exits
Write-Host "Arm C smoke started (pid $($proc.Id)); log: $out.log"
if ($DryRun) {
    $proc.WaitForExit()
    Write-Host "Dry run exited with code $($proc.ExitCode)"
    exit $proc.ExitCode
}
Start-Sleep -Seconds 3
& (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $out
