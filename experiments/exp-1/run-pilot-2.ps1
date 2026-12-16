# Start tonight's re-pilot (pilot-2.json: t5 and t6 twice, ledgerly and mdsite
# once) from the runner in Catalysta-pilot\bin (built from c5a889a, the same
# build as pilot attempt 2), then show live progress bars.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-pilot-2.ps1
#
# The runner keeps going if this window is closed; reopen the bars with
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\watch-progress.ps1 -Out ..\Catalysta-pilot\out-2
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$exe = Join-Path $pilot 'bin\catalysta-exp.exe'
$out = Join-Path $pilot 'out-2'
if (Test-Path $out) { throw "$out already exists; move it away first" }
$plan = Join-Path $repo 'experiments\exp-1\pilot-2.json'
$copies = Join-Path $pilot 'copies'
$runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`""
$log = Join-Path $pilot 'pilot-2.log'
$proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
    -RedirectStandardError $log -WindowStyle Hidden -PassThru
Write-Host "pilot-2 started (pid $($proc.Id)); log: $log"
Start-Sleep -Seconds 2
& (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $out
