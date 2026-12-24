# Makes the one build that the build check, the pilot, the scored nights and the
# probes all use (B-023, D-080), into Catalysta-pilot\bin-rerun with its commit
# and hashes. Run it once, after the smoke runs are judged and the K-044 and
# K-045 pull request is merged, on a clean checkout of `main`:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\experiments\exp-1-rerun\build.ps1
. (Join-Path $PSScriptRoot 'launcher.ps1')
if (Test-Path $bin) { throw "$bin already exists; the build is made once. Move it away to replace it." }
Push-Location $repo
try {
    if (git status --porcelain) { throw 'the checkout has uncommitted changes' }
    cargo build --release --locked -p catalysta-exp -p catalysta-mock
    if ($LASTEXITCODE -ne 0) { throw "the build failed with code $LASTEXITCODE" }
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item target\release\catalysta-exp.exe, target\release\catalysta-mock.exe $bin
    git rev-parse HEAD | Set-Content -Encoding ascii (Join-Path $bin 'commit.txt')
    'catalysta-exp.exe', 'catalysta-mock.exe', 'commit.txt' | ForEach-Object {
        '{0}  {1}' -f (Get-FileHash (Join-Path $bin $_) -Algorithm SHA256).Hash.ToLower(), $_
    } | Set-Content -Encoding ascii (Join-Path $bin 'sha256.txt')
} finally {
    Pop-Location
}
Write-Host "Built into ${bin}:"
Get-Content (Join-Path $bin 'commit.txt'), (Join-Path $bin 'sha256.txt')
