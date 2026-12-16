# Re-pilot 3 on the final settings (D-057, D-058, D-059), one night, in the
# background:
#   1. Arm R (pilot-3.json: the scored plan.json with only its name changed,
#      so seeds and caps match the scored runs): t1, t2, t3, t6, t5 and the
#      two W2 apps, 2 repeats each, 14 runs, into out-3. --max-hours keeps it
#      to about 7.75 h; blocks it does not reach resume on a later night.
#   2. The A/B/D live check (smoke-abd-2.json: ledgerly once per arm at 32k,
#      at most 80 steps and 45 minutes each), into out-smoke-2.
# Both from Catalysta-pilot\bin-pilot3, frozen from the commit in its
# BUILT_FROM.txt. Then it shows progress bars. Closing this window does not
# stop the runs; reopen the bars with watch-progress.ps1 -Out ..\Catalysta-pilot\out-3
# (or out-smoke-2).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-tonight-3.ps1
param([switch]$Batch)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$copies = Join-Path $pilot 'copies'
$exe = Join-Path $pilot 'bin-pilot3\catalysta-exp.exe'
$jobs = @(
    @{ Plan = 'pilot-3.json'; Out = (Join-Path $pilot 'out-3');
       Extra = '--max-hours 7.75 --expect-w1-mins 20 --expect-w2-mins 45' },
    @{ Plan = 'smoke-abd-2.json'; Out = (Join-Path $pilot 'out-smoke-2'); Extra = '' }
)

if ($Batch) {
    # Start-Process with file redirection, never `2> file` (K-035).
    foreach ($job in $jobs) {
        $plan = Join-Path $PSScriptRoot $job.Plan
        $runArgs = "run --plan `"$plan`" --out `"$($job.Out)`" --copies `"$copies`" $($job.Extra)".Trim()
        try {
            $proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
                -RedirectStandardError "$($job.Out).log" -RedirectStandardOutput "$($job.Out).out.log" `
                -WindowStyle Hidden -PassThru -Wait
            Add-Content -Path "$($job.Out).out.log" -Value "exit code $($proc.ExitCode)"
        } catch {
            # Go on to the next job; one failed job must not lose the night.
            Add-Content -Path "$($job.Out).out.log" -Value "failed to run: $_"
        }
    }
    exit 0
}

if (-not (Test-Path $exe)) { throw "missing runner $exe" }
try {
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
} catch {
    throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
}
foreach ($job in $jobs) {
    if (Test-Path $job.Out) { throw "$($job.Out) already exists; move it away first" }
}
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
$self = $MyInvocation.MyCommand.Path
$proc = Start-Process -FilePath 'powershell' -WindowStyle Hidden -PassThru -WorkingDirectory $repo `
    -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$self`" -Batch"
Write-Host "Tonight's re-pilot started in the background (pid $($proc.Id)). Logs: $($jobs[0].Out).log, $($jobs[1].Out).log"
Start-Sleep -Seconds 3
foreach ($job in $jobs) {
    Write-Host "Watching $($job.Plan) ..."
    & (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $job.Out
}
Write-Host 'All of tonight''s runs are done.'
