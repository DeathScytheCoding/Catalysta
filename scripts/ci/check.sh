#!/usr/bin/env bash
# Runs the project's checks, the same way on a developer's machine and in CI. See docs/CI.md.
#
# Usage: bash scripts/ci/check.sh [all|rust|frontend|docs|audit]
#   all       rust, frontend and docs (the default)
#   audit     the security audits, which need the network
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

FRONTEND_DIR="apps/desktop/frontend"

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

check_rust()
{
    select_packages
    step cargo fmt --all --check
    step cargo build --locked "${PACKAGES[@]}"
    step cargo clippy --locked "${PACKAGES[@]}" --all-targets --all-features -- -D warnings
    step cargo test --locked "${PACKAGES[@]}"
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
