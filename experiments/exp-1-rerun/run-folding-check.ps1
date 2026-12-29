# The folding check at 64k (never scored): Arm C beside Arm B, which
# differ only in folding (D-109), with the same tools and prompts.
#
#   -Part Tasks   two long conversations with three and two of the development
#                 tasks in a row; four runs, at most about 11.5 hours
#   -Part Apps    the three development apps, 110 minutes each; six runs, at
#                 most about 11.5 hours. -Round 2 repeats them once.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-folding-check.ps1 -Part Tasks -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-folding-check.ps1 -Part Tasks
#
# The same command resumes: runs with a record are kept.
param([Parameter(Mandatory = $true)][ValidateSet('Tasks', 'Apps')][string]$Part, [ValidateRange(1, 2)][int]$Round = 1, [switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
if ($Part -eq 'Tasks' -and $Round -ne 1) { throw 'only the apps have a second round' }
$name = "folding-$($Part.ToLower())$(if ($Round -eq 2) { '-2' })"
Start-Runs -Plan (Join-Path $PSScriptRoot "harness-check\$name.json") -OutName "out-$name-64k" -DryRun:$DryRun
