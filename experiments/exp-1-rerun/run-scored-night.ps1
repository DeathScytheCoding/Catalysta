# One scored night (B-025): whole blocks of the frozen plan, about 9 hours, into
# Catalysta-pilot\out-rerun-scored. Run it once per night, only after the user's
# go-ahead for that night; it goes on where the last one ended.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\run-scored-night.ps1
#
# It refuses to start unless the build and every file in frozen.sha256 (written
# at the freeze, B-024; paths relative to the folder that holds this repository)
# are unchanged. -DryRun runs two runs on the mock and needs no freeze.
param([double]$MaxHours = 9, [switch]$DryRun)
. (Join-Path $PSScriptRoot 'launcher.ps1')
$extra = '--max-runs 2'
if (-not $DryRun) {
    $checked = Assert-Hashes (Join-Path $PSScriptRoot 'frozen.sha256') (Split-Path -Parent $repo)
    Write-Host "$checked frozen files are unchanged"
    $hours = $MaxHours.ToString([Globalization.CultureInfo]::InvariantCulture)
    $extra = "--max-hours $hours --expect-w1-mins 30 --expect-w2-mins 60"
}
Start-Runs -Plan (Join-Path $PSScriptRoot 'plan.json') -OutName 'out-rerun-scored' -Extra $extra -DryRun:$DryRun
