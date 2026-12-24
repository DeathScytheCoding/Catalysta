# The build check (B-023, S10-Q5; not scored): Arm C once each on t1, t2, t6 and
# mdsite, which are used up for scoring. At most 3 h 15 min of model time.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-build-check.ps1 -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-build-check.ps1
param([switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
Start-Runs -Plan (Join-Path $PSScriptRoot 'build-check.json') -OutName 'out-rerun-build-check' -DryRun:$DryRun
