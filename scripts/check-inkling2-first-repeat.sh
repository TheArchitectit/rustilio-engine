#!/usr/bin/env bash
# Exact SQ10 first repeated physical L6 against independently acquired captures.
# The capture tree is external: this script never downloads model bytes.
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

# One exact test; the file digests and every read span are checked by the test.
cargo test --locked --features strata-native-index --test strata_native_index \
    first_repeated_native_l6_matches_tagged_conditioned_visit \
    -- --ignored --exact --nocapture
