# The pilot (B-023; never scored). Stage R runs Arm R on every candidate
# (pilot-r.json); it solved none of them, so stage R2 runs it on smaller
# versions (pilot-r2.json, into out-rerun-pilot-2). Stage AD runs Arms A and D on the first four tasks and two
# apps that Arm R solved (pilot-ad.json, written after stage R). It writes into
# stage R2's folder, which `catalysta-exp thresholds --out` then reads.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-pilot.ps1 -Stage R -DryRun
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-pilot.ps1 -Stage R
#
# Whole blocks until about -MaxHours have passed; the same command goes on the
# next night.
param([Parameter(Mandatory = $true)][ValidateSet('R', 'R2', 'AD')][string]$Stage, [double]$MaxHours = 9, [switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
$hours = $MaxHours.ToString([Globalization.CultureInfo]::InvariantCulture)
Start-Runs -Plan (Join-Path $PSScriptRoot "pilot-$($Stage.ToLower()).json") -OutName $(if ($Stage -eq 'R') { 'out-rerun-pilot' } else { 'out-rerun-pilot-2' }) `
    -Extra "--max-hours $hours --expect-w1-mins 45 --expect-w2-mins 60" -DryRun:$DryRun
