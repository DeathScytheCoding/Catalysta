# Tonight's runs, one after the other, in the background:
#   1. the re-pilot (pilot-2.json: t5 and t6 twice, ledgerly and mdsite once,
#      Arm R) from Catalysta-pilot\bin (built from c5a889a, like pilot attempt 2);
#   2. the live check of Arms A, B, and D (smoke-abd.json: ledgerly once per
#      arm at 32k, at most 80 steps and 45 minutes each) from
#      Catalysta-pilot\bin-smoke (built from e5b7c4a).
# Then it shows progress bars for each. Closing this window does not stop the
# runs; reopen the bars with watch-progress.ps1 -Out ..\Catalysta-pilot\out-2
# (or out-smoke).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\run-tonight.ps1
param([switch]$Batch)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$copies = Join-Path $pilot 'copies'
$jobs = @(
    @{ Exe = (Join-Path $pilot 'bin\catalysta-exp.exe'); Plan = 'pilot-2.json'; Out = (Join-Path $pilot 'out-2'); Log = (Join-Path $pilot 'pilot-2.log') },
    @{ Exe = (Join-Path $pilot 'bin-smoke\catalysta-exp.exe'); Plan = 'smoke-abd.json'; Out = (Join-Path $pilot 'out-smoke'); Log = (Join-Path $pilot 'smoke-abd.log') }
)

if ($Batch) {
    # The background part: run each job to the end, in order.
    # Each runner writes its stderr straight to its log file through
    # Start-Process. Do not use `2> $job.Log` here: Windows PowerShell 5.1
    # stops reading a native command's redirected stderr under
    # $ErrorActionPreference = 'Stop', the pipe fills, and the runner blocks
    # on its next progress line for good (K-035).
    foreach ($job in $jobs) {
        $plan = Join-Path $PSScriptRoot $job.Plan
        $runArgs = "run --plan `"$plan`" --out `"$($job.Out)`" --copies `"$copies`""
        $stdout = [System.IO.Path]::ChangeExtension($job.Log, '.out.log')
        try {
            $proc = Start-Process -FilePath $job.Exe -ArgumentList $runArgs -WorkingDirectory $repo `
                -RedirectStandardError $job.Log -RedirectStandardOutput $stdout `
                -WindowStyle Hidden -PassThru -Wait
            Add-Content -Path $stdout -Value "exit code $($proc.ExitCode)"
        } catch {
            # Go on to the next job; one failed job must not lose the night.
            Add-Content -Path $stdout -Value "failed to run: $_"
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
$self = $MyInvocation.MyCommand.Path
$proc = Start-Process -FilePath 'powershell' -WindowStyle Hidden -PassThru -WorkingDirectory $repo `
    -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$self`" -Batch"
Write-Host "Tonight's runs started in the background (pid $($proc.Id)). Logs: $($jobs[0].Log), $($jobs[1].Log)"
Start-Sleep -Seconds 3
foreach ($job in $jobs) {
    Write-Host "Watching $($job.Plan) ..."
    & (Join-Path $PSScriptRoot 'watch-progress.ps1') -Out $job.Out
}
Write-Host 'All of tonight''s runs are done.'
