# Check the trimmed W2 apps with Arm R (S6-Q14): w2-check.json runs ledgerly
# (30 requirements) and mdsite (21) once each at 131,072 tokens from a
# runner built after D-059 (every arm: 4,096 thinking + 4,096 output tokens,
# thinking budget sent, cut-off message) in Catalysta-pilot\bin-w2check
# (d2746f8), into out-w2-check, then
# shows a progress bar. The run goes on if this window is closed; reopen the
# bar with watch-progress.ps1 -Out ..\Catalysta-pilot\out-w2-check.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-w2-check.ps1
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$exe = Join-Path $pilot 'bin-w2check\catalysta-exp.exe'
$out = Join-Path $pilot 'out-w2-check'
$copies = Join-Path $pilot 'copies'
if (Test-Path $out) { throw "$out already exists; move it away first" }
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
try {
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
} catch {
    throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
}
$plan = Join-Path $PSScriptRoot 'w2-check.json'
$runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`""
# Start-Process with file redirection, never `2> file` (K-035).
$proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
    -RedirectStandardError "$out.log" -RedirectStandardOutput "$out.out.log" -WindowStyle Hidden -PassThru
Write-Host "Arm R check of the trimmed W2 apps started (pid $($proc.Id)); log: $out.log"
Start-Sleep -Seconds 3
& (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $out
