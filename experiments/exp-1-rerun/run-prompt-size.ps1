# The prompt size test: Small, Medium and Large system prompts with the 128k
# window on the three development apps, never scored for EXP-1. One run after
# another; the order of the prompts turns from app to app, so that none of them
# always runs first. The same command resumes: runs with a record are kept.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-prompt-size.ps1 -Rounds 1 -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-prompt-size.ps1 -Rounds 1
#
# -Rounds 1 makes nine runs, at most about 11.5 hours; -Rounds 2 adds nine more.
param([ValidateRange(1, 2)][int]$Rounds = 1, [switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')

$apps = 'w2-a4b-pipesim', 'w2-a3b-gridcalc', 'w2-a5b-ticketdesk'
$sizes = 'small', 'medium', 'large'

Assert-Build
if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
    throw "$copies is not empty; is a run still going? If not, move abandoned copies away (K-028)"
}
foreach ($size in $sizes) {
    if (-not (Test-Path (Join-Path $PSScriptRoot "prompt-size\system-$size.md"))) { throw "missing prompt-size\system-$size.md" }
}
if (-not $DryRun) { Assert-ModelServer }

$suffix = if ($DryRun) { '-dry' } else { '' }
for ($round = 0; $round -lt $Rounds; $round++) {
    for ($a = 0; $a -lt $apps.Count; $a++) {
        for ($s = 0; $s -lt $sizes.Count; $s++) {
            $size = $sizes[($s + $a + $round) % $sizes.Count]
            $app = $apps[$a]
            $out = Join-Path $pilot "out-prompt-size-$size$suffix"
            $done = @(Get-ChildItem -File (Join-Path $out 'runs') -Filter '*.json' -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -like "*$app*" })
            if ($done.Count -gt $round) { continue }
            $plan = Join-Path $PSScriptRoot "prompt-size\$size.json"
            # --max-runs counts the runs that have a record too.
            $runArgs = "run --plan `"$plan`" --out `"$out`" --copies `"$copies`" --only $app --max-runs $($round + 1)"
            if ($DryRun) { $runArgs += " --dry-run --mock `"$mock`"" }
            $log = "$out-$app-r$round-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
            Write-Host "$(Get-Date -Format 'HH:mm') round $($round + 1): $app with the $size prompt"
            $proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
                -RedirectStandardError "$log.log" -RedirectStandardOutput "$log.out.log" -WindowStyle Hidden -PassThru
            $null = $proc.Handle  # keep the handle, so ExitCode is known after it exits
            $proc.WaitForExit()
            $failed = @(Select-String -LiteralPath "$log.log" -Pattern 'runner error' -SimpleMatch)
            if ($proc.ExitCode -ne 0 -or $failed.Count -gt 0) { throw "the run failed; see $log.log" }
        }
    }
}
Write-Host "$(Get-Date -Format 'HH:mm') finished"
