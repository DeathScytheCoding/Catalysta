# Re-smoke of Arms A and C after the smoke fixes (fold prompt cap, D-065
# compaction absorbing summaries; not scored): ledgerly once per arm at 32k,
# 80 steps and 45 min each, as smoke-c.json. About 1.5 h of model time, into
# Catalysta-pilot\out-smoke-ac, from the runner frozen in bin-smoke-ac.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-smoke-ac.ps1
#
# -Tag -2 runs the second re-smoke (bin-smoke-ac-2, out-smoke-ac-2), after D-065
# was revised to merge absorbed summaries without the model.
#
# -DryRun runs the same background path against the scripted mock instead
# (no model server needed) into out-smoke-ac-dry, to check the launcher first.
param([switch]$DryRun, [string]$Tag = '')
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$bin = Join-Path $pilot "bin-smoke-ac$Tag"
$exe = Join-Path $bin 'catalysta-exp.exe'
$out = Join-Path $pilot ($(if ($DryRun) { "out-smoke-ac$Tag-dry" } else { "out-smoke-ac$Tag" }))
$copies = Join-Path $pilot 'copies'
$plan = Join-Path $PSScriptRoot 'smoke-ac.json'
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
Write-Host "Arm A/C re-smoke started (pid $($proc.Id)); log: $out.log"
if ($DryRun) {
    $proc.WaitForExit()
    Write-Host "Dry run exited with code $($proc.ExitCode)"
    exit $proc.ExitCode
}
Start-Sleep -Seconds 3
& (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $out
