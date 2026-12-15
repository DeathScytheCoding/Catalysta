# Re-run Arm R on mdsite r1 under the raised W2 token cap (S6-Q17, D-061):
# re-pilot 3's mdsite r1 ended on the old 20 M cap. r-rerun.json is the frozen
# plan.json with Arm R only; `--only w2-a2-mdsite` keeps the scored run
# indices and seeds. r0 already has a valid Arm R run, so its record from
# out-3 is placed in the output folder under this plan's run name first; the
# runner's resume then skips it and runs r1 only (about 45-75 min), into
# Catalysta-pilot\out-r-rerun, from the runner frozen in bin-scored.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-r-rerun.ps1
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$exe = Join-Path $pilot 'bin-scored\catalysta-exp.exe'
$out = Join-Path $pilot 'out-r-rerun'
$copies = Join-Path $pilot 'copies'
$plan = Join-Path $PSScriptRoot 'r-rerun.json'
if (-not (Test-Path $exe)) { throw "missing runner $exe" }
if (Test-Path $out) { throw "$out already exists; move it away first" }
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
try {
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
} catch {
    throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
}
# r0's existing Arm R run, under the name this plan gives it.
$r0 = & $exe schedule --plan $plan | ConvertFrom-Json |
    Where-Object { $_.subject -eq 'w2-a2-mdsite' -and $_.repeat -eq 0 }
$name = '{0:D4}-w2-a2-mdsite-r0-R' -f [int]$r0.index
New-Item -ItemType Directory -Force (Join-Path $out 'runs') | Out-Null
foreach ($ext in 'json', 'sqlite') {
    Copy-Item (Join-Path $pilot "out-3\runs\0009-w2-a2-mdsite-r0-R.$ext") (Join-Path $out "runs\$name.$ext")
}
$runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`" --only w2-a2-mdsite"
# Start-Process with file redirection, never `2> file` (K-035).
$proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
    -RedirectStandardError "$out.log" -RedirectStandardOutput "$out.out.log" -WindowStyle Hidden -PassThru
Write-Host "Arm R re-run of mdsite r1 started (pid $($proc.Id)); log: $out.log"
Start-Sleep -Seconds 3
& (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $out
