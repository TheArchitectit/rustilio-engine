#!/usr/bin/env bash
# spec: product-evidence-17
# Exact SQ10 first repeated physical L6 against independently acquired captures.
# The capture tree is external: this script never downloads model bytes.
#
# The gate is `first_repeated_native_l6_matches_tagged_conditioned_visit`, a lib
# unit test in `src/strata_native_index/first_local_visit.rs`. It is NOT in the
# `strata_native_index` integration target: selecting that target filters to zero
# tests and exits 0, which reads as a pass. This runner therefore selects --lib,
# names the test with --exact, and requires the run to report exactly one running
# test and exactly one passed, so a filter that matches nothing is a failure
# instead of a silent green.
#
# The count line is asserted as `1 passed; 0 failed; 0 ignored; 0 measured` and
# NOT as `0 filtered out`: libtest always reports the unselected remainder of the
# lib binary there (104 filtered out when one of 105 is selected), so requiring
# zero would fail every real run.
set -euo pipefail
if [[ "$#" -gt 1 ]]; then
    printf 'usage: %s [capture-root]\n' "$0" >&2
    exit 2
fi
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

if [[ -n "${INKLING_NATIVE_FIRST_REPEAT_ROOT:-}" ]]; then
    root=$INKLING_NATIVE_FIRST_REPEAT_ROOT
elif [[ "$#" == 1 ]]; then
    root=$1
else
    printf 'usage: %s [capture-root]\n' "$0" >&2
    printf 'Set INKLING_NATIVE_FIRST_REPEAT_ROOT or pass the capture root.\n' >&2
    exit 2
fi
if [[ ! -d "$root" ]]; then
    printf 'capture root is not a directory: %s\n' "$root" >&2
    exit 2
fi
root=$(realpath -- "$root")

# Existing per-gate roots take precedence; otherwise use the documented layout.
export INKLING_NATIVE_METADATA=${INKLING_NATIVE_METADATA:-$root/metadata}
export INKLING_NATIVE_FIRST_REPEAT=${INKLING_NATIVE_FIRST_REPEAT:-$root/first-repeat}
export INKLING_NATIVE_FIRST_LOCAL_VISIT=${INKLING_NATIVE_FIRST_LOCAL_VISIT:-$root/first-local}
export INKLING_NATIVE_FIRST_GLOBAL_VISIT=${INKLING_NATIVE_FIRST_GLOBAL_VISIT:-$root/first-global}
export INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION=${INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION:-$root/first-core-pass}

# Accept a metadata pointer directly at the sq10 folder.
if [[ ! -d "$INKLING_NATIVE_METADATA/sq10" && -f "$INKLING_NATIVE_METADATA/header.json" ]]; then
    INKLING_NATIVE_METADATA=$(dirname -- "$INKLING_NATIVE_METADATA")
    export INKLING_NATIVE_METADATA
fi

required=(
    "$INKLING_NATIVE_METADATA/sq10/header.json"
    "$INKLING_NATIVE_METADATA/sq10/header.bin"
    "$INKLING_NATIVE_METADATA/sq10/section0.bin"
    "$INKLING_NATIVE_METADATA/sq10/section3.bin"
    "$INKLING_NATIVE_FIRST_REPEAT/static-report.json"
    "$INKLING_NATIVE_FIRST_REPEAT/expert-report.json"
    "$INKLING_NATIVE_FIRST_REPEAT/precache.tsv"
    "$INKLING_NATIVE_FIRST_REPEAT/attention-to-depth.tsv"
    "$INKLING_NATIVE_FIRST_REPEAT/final.tsv"
    "$INKLING_NATIVE_FIRST_REPEAT/projection.tsv"
    "$INKLING_NATIVE_FIRST_LOCAL_VISIT/attention-to-depth.tsv"
    "$INKLING_NATIVE_FIRST_GLOBAL_VISIT/final.tsv"
    "$INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION/L12/attention-to-depth.tsv"
    "$INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION/L17/final.tsv"
)
missing=0
for path in "${required[@]}"; do
    if [[ ! -f "$path" ]]; then
        printf 'missing capture file: %s\n' "$path" >&2
        missing=1
    fi
done
if [[ ! -d "$INKLING_NATIVE_FIRST_REPEAT/ranges" ]]; then
    printf 'missing capture directory: %s\n' "$INKLING_NATIVE_FIRST_REPEAT/ranges" >&2
    missing=1
fi
if ((missing)); then
    printf 'capture root: %s\n' "$root" >&2
    printf 'layout: metadata/sq10, first-repeat, first-local, first-global, first-core-pass\n' >&2
    exit 1
fi

# Validate the exact file hashes the test pins before invoking Cargo. The test
# repeats these checks; failing here names the file without a 1 GB range load.
bad=0
while IFS=$'\t' read -r var rel want; do
    [[ -z "$var" || "$var" == \#* ]] && continue
    path=${!var}/$rel
    got=$(sha256sum "$path" | cut -d' ' -f1)
    if [[ "$got" != "$want" ]]; then
        printf 'pinned hash mismatch: %s\n  want %s\n  got  %s\n' "$path" "$want" "$got" >&2
        bad=1
    fi
done < scripts/inkling2-first-repeat-captures.tsv
if ((bad)); then
    printf 'capture hashes do not match the pinned repeated-L6 set\n' >&2
    exit 1
fi
printf 'capture hashes match scripts/inkling2-first-repeat-captures.tsv\n'

# One named lib test, then a count assertion. Without the count check a filter
# that selects nothing in the chosen target exits 0 and would be reported green.
# The name is the module-qualified path the harness reports: a bare test name
# under --exact matches nothing and is the same silent pass. The filtered-out
# field is deliberately not pinned: libtest always reports the unselected
# remainder there (104 filtered out when one of 105 is selected), so a zero there
# would fail every real run and the trap is closed by the passed/running counts.
test_name=strata_native_index::first_local_visit::tests::first_repeated_native_l6_matches_tagged_conditioned_visit
log=$(mktemp)
trap 'rm -f -- "$log"' EXIT
set +e
cargo test --locked --features strata-native-index --lib "$test_name" \
    -- --ignored --exact --nocapture 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
set -e
((status == 0)) || { printf 'cargo test exited %s\n' "$status" >&2; exit 1; }
grep -qx 'running 1 test' "$log" \
    || { printf 'harness did not report exactly one running test\n' >&2
         grep '^running ' "$log" >&2 || printf 'no running line\n' >&2
         exit 1; }
grep -qx "test $test_name ... ok" "$log" \
    || { printf 'test did not report ok: %s\n' "$test_name" >&2; exit 1; }
grep -qE '^test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured;' "$log" \
    || { printf 'expected exactly one passed test and nothing ignored\n' >&2
         grep '^test result:' "$log" >&2 || printf 'no test result line\n' >&2
         exit 1; }
printf 'repeated-L6 capture gate PASS: %s\n' "$test_name"
