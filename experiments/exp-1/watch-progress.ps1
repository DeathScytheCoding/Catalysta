# Show a live progress bar for a catalysta-exp run.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\watch-progress.ps1 -Out "E:\Software Projects\Catalysta-pilot\out"
#
# Reads progress.json (written by `catalysta-exp run` at every step) every few
# seconds and draws two PowerShell progress bars: runs done, and the current
# run's steps. Press Ctrl-C to stop watching; the run itself keeps going.
param(
    [Parameter(Mandatory = $true)][string]$Out,
    [int]$EverySeconds = 5
)

function Format-Span([long]$secs) {
    $t = [TimeSpan]::FromSeconds($secs)
    if ($t.TotalHours -ge 1) { return '{0}h{1:00}m' -f [int][Math]::Floor($t.TotalHours), $t.Minutes }
    if ($t.TotalMinutes -ge 1) { return '{0}m{1:00}s' -f $t.Minutes, $t.Seconds }
    return '{0}s' -f $t.Seconds
}

$path = Join-Path $Out 'progress.json'
while ($true) {
    if (-not (Test-Path $path)) {
        Write-Progress -Id 1 -Activity 'EXP-1 run' -Status "waiting for $path"
        Start-Sleep -Seconds $EverySeconds
        continue
    }
    try {
        $p = Get-Content $path -Raw | ConvertFrom-Json
    } catch {
        Start-Sleep -Seconds 1
        continue
    }
    $total = [Math]::Max(1, [int]$p.runsTotal)
    $done = [int]$p.runsFinished
    $age = [long]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - [long]$p.updatedAt)
    $left = if ($p.expectedLeftSecs -gt 0) {
        'about {0} left (at most {1})' -f (Format-Span $p.expectedLeftSecs), (Format-Span $p.atMostLeftSecs)
    } else { 'time left: after the first timed step' }
    $runsPercent = [int](100 * $done / $total)
    Write-Progress -Id 1 -Activity "EXP-1 run: $done of $total runs done" `
        -Status ("{0} elapsed, {1} (updated {2} ago)" -f (Format-Span $p.elapsedSecs), $left, (Format-Span $age)) `
        -PercentComplete $runsPercent
    if ($p.currentRun) {
        $cap = [Math]::Max(1, [int]$p.currentMaxSteps)
        $step = [int]$p.currentStep
        Write-Progress -Id 2 -ParentId 1 -Activity ("Run {0}: {1} (arm {2})" -f $p.currentRun, $p.currentSubject, $p.currentArm) `
            -Status ("step {0} of at most {1} (runs usually end before the cap)" -f $step, $cap) `
            -PercentComplete ([Math]::Min(100, [int](100 * $step / $cap)))
    } else {
        Write-Progress -Id 2 -ParentId 1 -Activity 'Between runs' -Completed
    }
    if ($done -ge $total -and -not $p.currentRun) {
        Write-Progress -Id 2 -Completed -Activity 'done'
        Write-Progress -Id 1 -Completed -Activity 'done'
        Write-Host ("All {0} runs finished after {1}." -f $total, (Format-Span $p.elapsedSecs))
        break
    }
    Start-Sleep -Seconds $EverySeconds
}
