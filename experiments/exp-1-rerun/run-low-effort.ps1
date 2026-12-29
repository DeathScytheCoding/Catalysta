# The low effort test (never scored): the harness check's six app runs again,
# with low instead of high reasoning and nothing else changed. The plan keeps
# all subjects, so every run has the seed it had in the harness check.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-low-effort.ps1 -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-low-effort.ps1
#
# Six runs, at most about 7.7 hours. The same command resumes: runs with a
# record are kept.
param([switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')

Assert-Build
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; is a run still going? If not, move abandoned copies away (K-028)"
}
if (-not $DryRun) { Assert-ModelServer }
$out = Join-Path $pilot $(if ($DryRun) { 'out-low-effort-dry' } else { 'out-low-effort' })
$plan = Join-Path $PSScriptRoot 'harness-check\low.json'
foreach ($app in 'w2-a4b-pipesim', 'w2-a5b-ticketdesk', 'w2-a3b-gridcalc') {
    $runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`" --only $app"
    if ($DryRun) { $runArgs += " --dry-run --mock `"$mock`"" }
    $log = "$out-$app-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
    Write-Host "$(Get-Date -Format 'HH:mm') $app"
    $proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
        -RedirectStandardError "$log.log" -RedirectStandardOutput "$log.out.log" -WindowStyle Hidden -PassThru
    $null = $proc.Handle  # keep the handle, so ExitCode is known after it exits
    $proc.WaitForExit()
    $failed = @(Select-String -LiteralPath "$log.log" -Pattern 'runner error' -SimpleMatch)
    if ($proc.ExitCode -ne 0 -or $failed.Count -gt 0) { throw "a run failed; see $log.log" }
}
Write-Host "$(Get-Date -Format 'HH:mm') finished"
