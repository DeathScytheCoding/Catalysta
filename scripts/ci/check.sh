#!/usr/bin/env bash
# Runs the project's checks, the same way on a developer's machine and in CI. See docs/CI.md.
#
# Usage: bash scripts/ci/check.sh [all|rust|frontend|docs|audit]
#   all       rust, frontend and docs (the default)
#   audit     the security audits, which need the network
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

FRONTEND_DIR="apps/desktop/frontend"
# The two soaks wait for each other inside one process, so each gets its own.
SOAK_FILTER="zero_requests_overflow"
SOAKS=(zero_requests_overflow_the_true_window zero_requests_overflow_with_the_product_policy)

step()
{
    printf '\n==> %s\n' "$*"
    "$@"
}

# The desktop crate needs WebKitGTK on Linux; without it, check the other crates.
select_packages()
{
    PACKAGES=(--workspace)
    if [[ "$(uname -s)" == "Linux" ]] && ! pkg-config --exists webkit2gtk-4.1 2>/dev/null
    then
        PACKAGES=(-p catalysta-core -p catalysta-exp -p catalysta-mock)
        echo "NOT CHECKED: the desktop crate, because libwebkit2gtk-4.1-dev is not installed."
    fi
}

run_soaks()
{
    local pids=() logs=() failed=0 log_dir index
    log_dir="$(mktemp -d)"
    printf '\n==> context soaks, one process each\n'
    for index in "${!SOAKS[@]}"
    do
        logs[index]="$log_dir/${SOAKS[index]}.log"
        cargo test --locked "${PACKAGES[@]}" --test context_soak "${SOAKS[index]}" -- --exact \
            > "${logs[index]}" 2>&1 &
        pids[index]=$!
    done
    for index in "${!SOAKS[@]}"
    do
        if ! wait "${pids[index]}"
        then
            failed=1
        # A renamed soak would match nothing and still pass.
        elif ! grep -q '^test result: ok. 1 passed' "${logs[index]}"
        then
            echo "No test named ${SOAKS[index]} ran." >&2
            failed=1
        fi
        cat "${logs[index]}"
    done
    rm -rf "$log_dir"
    return "$failed"
}

check_rust()
{
    select_packages
    step cargo fmt --all --check
    step cargo build --locked "${PACKAGES[@]}"
    step cargo clippy --locked "${PACKAGES[@]}" --all-targets --all-features -- -D warnings
    step cargo test --locked "${PACKAGES[@]}" -- --skip "$SOAK_FILTER"
    run_soaks
}

check_frontend()
{
    pushd "$FRONTEND_DIR" > /dev/null
    if [[ ! -d node_modules ]]
    then
        step npm ci
    fi
    step npm run typecheck
    step npm run lint
    step npm run format:check
    step npm test
    step npm run build
    popd > /dev/null
}

check_docs()
{
    step node scripts/ci/check-links.cjs
}

check_audit()
{
    step cargo audit
    pushd "$FRONTEND_DIR" > /dev/null
    step npm audit --audit-level=moderate
    popd > /dev/null
}

case "${1:-all}" in
    all)
        check_docs
        check_frontend
        check_rust
        ;;
    rust) check_rust ;;
    frontend) check_frontend ;;
    docs) check_docs ;;
    audit) check_audit ;;
    *)
        echo "Usage: bash scripts/ci/check.sh [all|rust|frontend|docs|audit]" >&2
        exit 2
        ;;
esac

printf '\nChecks passed: %s\n' "${1:-all}"
