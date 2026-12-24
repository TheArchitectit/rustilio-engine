#!/usr/bin/env bash
# Gate wrapper for a main-based branch.
#
# Runs the gates that work on this tree and reports the DevGate-only gates as
# NOT_RUN unless the wiring branch's `.devgate/` AND `.guardrails/` overlay
# (scope.json, secret-allowlist.json) are both present. A bare `.devgate/`
# without the overlay scans a different tree and is not evidence.
#
# Exit 0 only when every (a) gate passed. (b) NOT_RUN rows do not fail the
# wrapper; they are reported with their blocker.
set -uo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." || exit 2
ROOT="$PWD"
fail=0

run() {
    local name="$1"
    shift
    printf '\n== %s ==\n' "$name"
    if "$@"; then
        echo "PASS $name"
    else
        echo "FAIL $name"
        fail=1
    fi
}

# (a) Gates that run on this branch.
run fmt cargo fmt --all -- --check
run default-tests cargo test --locked
run all-features cargo test --locked --all-features
# The -A is only for the pre-existing gqa.rs:148 lint on local rustc 1.97.1.
# On CI 1.100.1 run clippy without it and require zero warnings.
run clippy cargo clippy --locked --all-targets --all-features -- \
    -D warnings -A clippy::needless_range_loop
run release-build cargo build --locked --release --all-features

OPENSPEC="${OPENSPEC:-openspec}"
if ! command -v "$OPENSPEC" >/dev/null 2>&1 \
    && [ -x /home/build-host/.npm-global/bin/openspec ]; then
    OPENSPEC=/home/build-host/.npm-global/bin/openspec
fi
if command -v "$OPENSPEC" >/dev/null 2>&1; then
    run openspec "$OPENSPEC" validate --all --strict
else
    echo "FAIL openspec: CLI not found (set OPENSPEC=path/to/openspec)"
    fail=1
fi

# (b) DevGate-only gates.
wiring=1
[ -d "$ROOT/.devgate/scripts" ] || wiring=0
[ -f "$ROOT/.guardrails/scope.json" ] || wiring=0
[ -f "$ROOT/.guardrails/secret-allowlist.json" ] || wiring=0

if [ "$wiring" -eq 1 ]; then
    run guardrails node .devgate/scripts/guardrails-scan.mjs
    run regression python3 .devgate/scripts/regression_check.py --all --fail-if-empty
    run secret bash .devgate/scripts/secret-scan.sh --repo . --all
    run traceability python3 .devgate/scripts/spec_traceability.py \
        --root . --require-dispositions
else
    for gate in guardrails regression secret traceability; do
        echo "NOT_RUN $gate: .devgate/ and the wiring .guardrails/ overlay are not on this branch"
    done
fi

if [ "$fail" -ne 0 ]; then
    echo
    echo "GATE WRAPPER: FAIL"
    exit 1
fi
echo
echo "GATE WRAPPER: PASS ((a) green; (b) NOT_RUN with the stated blocker)"
