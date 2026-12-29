# The folding check (never scored): Arm C (folding) beside Arm A (compaction
# only), both with the 32k window, once on each of the five development tasks
# that Arm R solved in both runs of the harness check.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-folding-check.ps1 -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-folding-check.ps1
#
# Ten runs, at most about 11 hours. The same command resumes.
param([switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
Start-Runs -Plan (Join-Path $PSScriptRoot 'harness-check\folding.json') -OutName 'out-folding-check' -DryRun:$DryRun
