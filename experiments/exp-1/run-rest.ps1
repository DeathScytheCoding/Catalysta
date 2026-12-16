# Finish the re-pilot and run the A/B/D smoke after a night was cut short
# (2026-12-14: a Windows update stopped run 4, and run 1 never started because
# a copy abandoned by the K-035 hang was still in the copy root).
#
# The re-pilot build (Catalysta-pilot\bin, c5a889a) cannot resume, but
# `--only SUBJECT` keeps each run's index and block seed. So each missing
# subject runs again on its own into its own folder:
#   ledgerly (run 1), t5 (runs 2 and 4; run 2 is a repeat of a finished run),
#   t6 (runs 0 and 5; run 0 is a repeat of a finished run).
# The finished runs in out-2 are left as they are; the repeats are extra data.
# Then the A/B/D live check (smoke-abd.json) from Catalysta-pilot\bin-smoke.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-rest.ps1
param([switch]$Batch)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$copies = Join-Path $pilot 'copies'
$repilot = Join-Path $PSScriptRoot 'pilot-2.json'
$bin = Join-Path $pilot 'bin\catalysta-exp.exe'
$jobs = @(
    @{ Exe = $bin; Plan = $repilot; Only = 'w2-a1-ledgerly'; Out = (Join-Path $pilot 'out-2b-ledgerly') },
    @{ Exe = $bin; Plan = $repilot; Only = 'w1-t5-server-timings'; Out = (Join-Path $pilot 'out-2b-t5') },
    @{ Exe = $bin; Plan = $repilot; Only = 'w1-t6-move-copy'; Out = (Join-Path $pilot 'out-2b-t6') },
    @{ Exe = (Join-Path $pilot 'bin-smoke\catalysta-exp.exe'); Plan = (Join-Path $PSScriptRoot 'smoke-abd.json'); Only = $null; Out = (Join-Path $pilot 'out-smoke') }
)

if ($Batch) {
    # Start-Process with file redirection, never `2> file` (K-035).
    foreach ($job in $jobs) {
        $runArgs = "run --plan `"$($job.Plan)`" --out `"$($job.Out)`" --copies `"$copies`""
        if ($job.Only) { $runArgs += " --only $($job.Only)" }
        $log = "$($job.Out).log"
        try {
            $proc = Start-Process -FilePath $job.Exe -ArgumentList $runArgs -WorkingDirectory $repo `
                -RedirectStandardError $log -RedirectStandardOutput "$($job.Out).out.log" `
                -WindowStyle Hidden -PassThru -Wait
            Add-Content -Path "$($job.Out).out.log" -Value "exit code $($proc.ExitCode)"
        } catch {
            Add-Content -Path "$($job.Out).out.log" -Value "failed to run: $_"
        }
    }
    exit 0
}

try {
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
} catch {
    throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
}
foreach ($job in $jobs) {
    if (-not (Test-Path $job.Exe)) { throw "missing runner $($job.Exe)" }
    if (Test-Path $job.Out) { throw "$($job.Out) already exists; move it away first" }
}
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; move abandoned copies away first (K-028)"
}
$self = $MyInvocation.MyCommand.Path
$proc = Start-Process -FilePath 'powershell' -WindowStyle Hidden -PassThru -WorkingDirectory $repo `
    -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$self`" -Batch"
Write-Host "The rest of the runs started in the background (pid $($proc.Id)); logs beside each out folder in $pilot"
Start-Sleep -Seconds 3
foreach ($job in $jobs) {
    Write-Host "Watching $($job.Out) ..."
    & (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $job.Out
}
Write-Host 'All of the remaining runs are done.'
