# Shared by the re-run's launchers (B-020); dot-sourced, does nothing by itself.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pilot = Join-Path (Split-Path -Parent $repo) 'Catalysta-pilot'
$bin = Join-Path $pilot 'bin-rerun'
$exe = Join-Path $bin 'catalysta-exp.exe'
$mock = Join-Path $bin 'catalysta-mock.exe'
$copies = Join-Path $pilot 'copies'

# Throws unless every file listed in $List ("<sha256>  <path>" per line, paths
# relative to $Base) exists with that hash. Returns how many were checked.
function Assert-Hashes([string]$List, [string]$Base) {
    if (-not (Test-Path $List)) { throw "missing $List" }
    $lines = @(Get-Content $List | Where-Object { $_.Trim() -and -not $_.StartsWith('#') })
    if ($lines.Count -eq 0) { throw "$List lists no files" }
    foreach ($line in $lines) {
        if ($line -notmatch '^([0-9a-fA-F]{64})\s+(.+)$') { throw "bad line in ${List}: $line" }
        $hash = $Matches[1]
        $path = Join-Path $Base $Matches[2].Trim()
        if (-not (Test-Path -LiteralPath $path)) { throw "missing file $path (listed in $List)" }
        if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $hash) {
            throw "$path differs from the hash in $List"
        }
    }
    return $lines.Count
}

# The one build of the re-run, unchanged since build.ps1 made it.
function Assert-Build {
    if (-not (Test-Path $exe)) { throw "missing runner $exe; run build.ps1 first" }
    $null = Assert-Hashes (Join-Path $bin 'sha256.txt') $bin
}

function Assert-ModelServer {
    try {
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 'http://127.0.0.1:8080/v1/models' | Out-Null
    } catch {
        throw 'The model server at http://127.0.0.1:8080 is not answering; start it first.'
    }
}

# Starts the runner on $Plan into Catalysta-pilot\$OutName in the background and
# shows its progress. The same command resumes: runs with a record are kept.
# A dry run uses the mock, waits, and goes to a folder of its own.
function Start-Runs([string]$Plan, [string]$OutName, [string]$Extra, [switch]$DryRun) {
    Assert-Build
    if (-not (Test-Path $Plan)) { throw "missing plan $Plan" }
    if (Get-ChildItem -Force $copies -ErrorAction SilentlyContinue) {
        throw "$copies is not empty; is a run still going? If not, move abandoned copies away (K-028)"
    }
    $out = Join-Path $pilot $(if ($DryRun) { "$OutName-dry" } else { $OutName })
    $runArgs = "run --plan `"$Plan`" --out `"$out`" --copies `"$copies`" $Extra"
    if ($DryRun) {
        if (Test-Path $out) { throw "$out already exists; move it away first" }
        $runArgs += " --dry-run --mock `"$mock`""
    } else {
        Assert-ModelServer
    }
    $log = "$out-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
    # Start-Process with file redirection, never `2> file` (K-035).
    $proc = Start-Process -FilePath $exe -ArgumentList $runArgs -WorkingDirectory $repo `
        -RedirectStandardError "$log.log" -RedirectStandardOutput "$log.out.log" -WindowStyle Hidden -PassThru
    $null = $proc.Handle  # keep the handle, so ExitCode is known after it exits
    Write-Host "Started (pid $($proc.Id)); log: $log.log"
    if ($DryRun) {
        $proc.WaitForExit()
        # The runner reports a failed run in its log and goes on, so count records.
        $failed = @(Select-String -LiteralPath "$log.log" -Pattern 'runner error' -SimpleMatch)
        $failed | ForEach-Object { Write-Host $_.Line }
        Write-Host "Dry run exited with code $($proc.ExitCode); $($failed.Count) run(s) failed"
        if ($proc.ExitCode -ne 0 -or $failed.Count -gt 0) { throw 'the dry run failed' }
        return
    }
    Start-Sleep -Seconds 3
    & (Join-Path $repo 'experiments\exp-1\watch-progress.ps1') -Out $out
}
