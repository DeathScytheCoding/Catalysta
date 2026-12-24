# The pilot (B-023; never scored). Stage R runs Arm R on every candidate
# (pilot-r.json). Stage AD runs Arms A and D on the first four tasks and two
# apps that Arm R solved (pilot-ad.json, written after stage R). Both write into
# one folder, which `catalysta-exp thresholds --out` then reads.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-pilot.ps1 -Stage R -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-pilot.ps1 -Stage R
#
# Whole blocks until about -MaxHours have passed; the same command goes on the
# next night.
param([Parameter(Mandatory = $true)][ValidateSet('R', 'AD')][string]$Stage, [double]$MaxHours = 9, [switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
$hours = $MaxHours.ToString([Globalization.CultureInfo]::InvariantCulture)
Start-Runs -Plan (Join-Path $PSScriptRoot "pilot-$($Stage.ToLower()).json") -OutName 'out-rerun-pilot' `
    -Extra "--max-hours $hours --expect-w1-mins 30 --expect-w2-mins 60" -DryRun:$DryRun
