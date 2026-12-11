# EXP-1 W1 t4 oracle: the hidden test, then the existing suites (no regressions).
$ErrorActionPreference = 'Continue'
Copy-Item .exp-suite/exp_t4.rs crates/catalysta-core/tests/exp_t4.rs -Force
cargo build -p catalysta-mock -p catalysta-exp
if ($LASTEXITCODE -ne 0) { Write-Output 'ORACLE: build failed'; exit 1 }
cargo test -p catalysta-core --test exp_t4
if ($LASTEXITCODE -ne 0) { Write-Output 'ORACLE: hidden test failed'; exit 1 }
cargo test -p catalysta-core -p catalysta-exp -p catalysta-mock
if ($LASTEXITCODE -ne 0) { Write-Output 'ORACLE: existing suites regressed'; exit 1 }
Write-Output 'ORACLE: pass'
exit 0
