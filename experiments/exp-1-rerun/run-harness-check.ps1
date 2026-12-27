# The harness check (plan, section 3; never scored): Arm R twice on every
# development subject, before any arm with a small window runs.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-harness-check.ps1 -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-harness-check.ps1
#
# Whole blocks until about -MaxHours have passed; the same command goes on later.
param([double]$MaxHours = 24, [switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
$hours = $MaxHours.ToString([Globalization.CultureInfo]::InvariantCulture)
Start-Runs -Plan (Join-Path $PSScriptRoot 'harness-check\plan.json') -OutName 'out-harness-check' `
    -Extra "--max-hours $hours --expect-w1-mins 65 --expect-w2-mins 80" -DryRun:$DryRun
