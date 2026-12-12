# EXP-1 W1 t2 oracle: the hidden test, then the existing suites (no regressions).
$ErrorActionPreference = 'Continue'
Copy-Item .exp-suite/exp_t2.rs crates/catalysta-exp/tests/exp_t2.rs -Force
cargo build -p catalysta-mock -p catalysta-exp
if ($LASTEXITCODE -ne 0) { Write-Output 'ORACLE: build failed'; exit 1 }
cargo test -p catalysta-exp --test exp_t2
if ($LASTEXITCODE -ne 0) { Write-Output 'ORACLE: hidden test failed'; exit 1 }
cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock
if ($LASTEXITCODE -ne 0) { Write-Output 'ORACLE: existing suites regressed'; exit 1 }
Write-Output 'ORACLE: pass'
exit 0
