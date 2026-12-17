# One scored EXP-1 night (S7-10, D-067): whole blocks of the frozen plan, about
# 9 hours, into Catalysta-pilot\out-scored, from the runner frozen in
# bin-scored-2. Run it once per night; it resumes where the last night ended.
# Arm R's 12 reused runs must already be placed (place-arm-r.ps1).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-scored-night.ps1
#
# -DryRun checks the same background path on the scripted mock, two runs,
# into out-scored-dry (no model server, no Arm R records needed).
param([switch]$DryRun)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$bin = Join-Path $pilot 'bin-scored-2'
$exe = Join-Path $bin 'catalysta-exp.exe'
$out = Join-Path $pilot ($(if ($DryRun) { 'out-scored-dry' } else { 'out-scored' }))
$copies = Join-Path $pilot 'copies'
$plan = Join-Path $PSScriptRoot 'plan.json'
if (-not (Test-Path $exe)) { throw "missing runner $exe" }
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
$runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`""
if ($DryRun) {
    if (Test-Path $out) { throw "$out already exists; move it away first" }
    $runArgs += " --dry-run --mock `"$(Join-Path $bin 'catalysta-mock.exe')`" --max-runs 2"
} else {
    $placed = @(Get-ChildItem (Join-Path $out 'runs') -Filter '*-R.json' -ErrorAction SilentlyContinue)
    if ($placed.Count -ne 12) {
        throw "found $($placed.Count) of Arm R's 12 reused runs in $out; run place-arm-r.ps1 first"
    }
    try {
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
    } catch {
        throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
    }
    $runArgs += ' --max-hours 9 --expect-w1-mins 22 --expect-w2-mins 75'
}
$stamp = Get-Date -Format 'yyyyMMdd-HHmm'
$log = "$out-$stamp"
# Start-Process with file redirection, never `2> file` (K-035).
$proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
    -RedirectStandardError "$log.log" -RedirectStandardOutput "$log.out.log" -WindowStyle Hidden -PassThru
$null = $proc.Handle  # keep the handle, so ExitCode is known after it exits
Write-Host "Scored night started (pid $($proc.Id)); log: $log.log"
if ($DryRun) {
    $proc.WaitForExit()
    Write-Host "Dry run exited with code $($proc.ExitCode)"
    exit $proc.ExitCode
}
Start-Sleep -Seconds 3
& (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $out
