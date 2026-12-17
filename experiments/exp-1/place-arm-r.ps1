# Place Arm R's reused runs in the scored output folder (freeze §6, D-061,
# D-067) under the names the scored plan gives them, so the runner's resume
# skips them. Run once, before the first scored night. Sources: re-pilot 3
# (out-3) for 11 runs and the 40 M-cap re-run (out-r-rerun) for mdsite r1.
# Runs are matched by subject and repeat: adding Arm C to plan.json kept every
# block's order and seed but moved run indices, so the names change.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1\place-arm-r.ps1
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$exe = Join-Path $pilot 'bin-scored-2\catalysta-exp.exe'
$out = Join-Path $pilot 'out-scored'
$plan = Join-Path $PSScriptRoot 'plan.json'
if (-not (Test-Path $exe)) { throw "missing runner $exe" }
$runs = & $exe schedule --plan $plan | ConvertFrom-Json | Where-Object { $_.arm -eq 'R' }
if ($runs.Count -ne 12) { throw "expected 12 Arm R runs in the plan, found $($runs.Count)" }
$runsDir = Join-Path $out 'runs'
New-Item -ItemType Directory -Force $runsDir | Out-Null
foreach ($run in $runs) {
    $source = if ($run.subject -eq 'w2-a2-mdsite' -and $run.repeat -eq 1) { 'out-r-rerun' } else { 'out-3' }
    $from = Get-ChildItem (Join-Path $pilot "$source\runs") -Filter "*-$($run.subject)-r$($run.repeat)-R.json"
    if ($from.Count -ne 1) { throw "expected one $($run.subject) r$($run.repeat) record in $source, found $($from.Count)" }
    $name = '{0:D4}-{1}-r{2}-R' -f [int]$run.index, $run.subject, $run.repeat
    foreach ($ext in 'json', 'sqlite') {
        $src = [IO.Path]::ChangeExtension($from[0].FullName, $ext)
        $dst = Join-Path $runsDir "$name.$ext"
        if (Test-Path $dst) { throw "$dst already exists" }
        Copy-Item $src $dst
    }
    Write-Host "placed $name from $source\$($from[0].BaseName)"
}
