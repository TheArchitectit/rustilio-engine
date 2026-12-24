#!/usr/bin/env bash
# Repeated-L6 capture gate wiring.
#
# Runs the opt-in SQ10 repeated-layer-6 native gates against a capture set that
# the caller supplies as a directory root or a tar archive. This script never
# acquires, downloads or fabricates captures, and it never reports a pass
# without running the pinned gates.
#
# Capture root contract (all paths below are relative to the root):
#
#   metadata/sq10/header.json           pack header from the tagged C++ reader
#   metadata/sq10/header.bin
#   metadata/sq10/section0.bin
#   metadata/sq10/section3.bin
#   pass0/L00                       first local visit
#   pass0/L01                       second local visit
#   pass0/L02 .. pass0/L04          later local visits
#   pass0/L05                       first global visit
#   pass0/L06                       first core visit (pass zero L6)
#   pass0/L07 .. pass0/L17          first core block and pass continuations
#   repeat1/L06                     first repeated L6
#   repeat1/L07 .. repeat1/L17      first repeat block and pass
#   repeat2/L06                     second repeated L6
#   repeat2/L07 .. repeat2/L17      second repeat pass
#
# Every layer directory holds exactly these five capture files plus its ranges:
#
#   static-report.json  expert-report.json  precache.tsv
#   attention-to-depth.tsv  final.tsv  ranges/<at>.bin
#
# The five capture files are digest-pinned inside the Rust gates themselves;
# this script does not duplicate those pins. It checks that the set is complete
# and self-consistent (report pack, layer, per-span length and sha256), then
# runs the gates and fails unless the expected number of pinned tests actually
# ran and passed. A missing, partial, truncated or mismatched set fails before
# any PASS line is printed.
#
# Usage:
#   check-repeat-l6-capture.sh --root DIR
#   check-repeat-l6-capture.sh --archive FILE.tar[.gz|.zst]
#   check-repeat-l6-capture.sh --root DIR --preflight
#   INKLING_REPEAT_L6_CAPTURE=DIR_OR_ARCHIVE check-repeat-l6-capture.sh
#
# Modes:
#   (default)    preflight, then run the pinned repeated-L6 gates.
#   --preflight  validate the capture set only; never reports PASS.
#
# Exit codes:
#   0  gates passed (or preflight only reported OK)
#   1  capture set invalid, or a gate failed
#   2  NOT_RUN: no capture root or archive was supplied (fail closed)
#   3  UNSUPPORTED: a required tool is missing on this host
#
# Notes:
#   - No network access, no driver, no device, no model weights.
#   - Archives are extracted to a private temporary directory that is removed
#     on exit; member names must be relative and free of "..".
set -euo pipefail

readonly SELF=${BASH_SOURCE[0]}
readonly EXPECTED_TESTS=11
readonly EXPECTED_PASSED="test result: ok. ${EXPECTED_TESTS} passed; 0 failed"

usage() {
  sed -n '3,60p' "$SELF" | sed 's/^# \{0,1\}//'
}

die() {
  local code=$1
  shift
  printf 'repeat-l6 capture gate: %s\n' "$*" >&2
  exit "$code"
}

mode=gate
source_arg=
while (($#)); do
  case $1 in
    --root)
      (($# >= 2)) || die 2 'usage: --root DIR'
      source_arg=root:$2
      shift 2
      ;;
    --archive)
      (($# >= 2)) || die 2 'usage: --archive FILE'
      source_arg=archive:$2
      shift 2
      ;;
    --preflight)
      mode=preflight
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die 2 "unknown argument: $1"
      ;;
  esac
done

if [[ -z $source_arg ]]; then
  if [[ -n ${INKLING_REPEAT_L6_CAPTURE:-} ]]; then
    case ${INKLING_REPEAT_L6_CAPTURE,,} in
      *.tar|*.tar.gz|*.tgz|*.tar.zst|*.tar.zstd)
        source_arg=archive:$INKLING_REPEAT_L6_CAPTURE
        ;;
      *)
        source_arg=root:$INKLING_REPEAT_L6_CAPTURE
        ;;
    esac
  fi
fi

# Fail closed: an absent capture set is NOT_RUN, never a pass.
if [[ -z $source_arg ]]; then
  printf 'NOT_RUN: no repeated-L6 capture root or archive supplied\n' >&2
  printf 'NOT_RUN: set --root DIR, --archive FILE, or INKLING_REPEAT_L6_CAPTURE\n' >&2
  exit 2
fi

kind=${source_arg%%:*}
source_path=${source_arg#*:}
[[ -n $source_path ]] || die 2 "empty path for $kind"

workdir=
cleanup() {
  if [[ -n $workdir ]]; then
    rm -rf -- "$workdir"
  fi
}
trap cleanup EXIT

resolve_root() {
  case $kind in
    root)
      [[ -d $source_path ]] || die 1 "capture root is not a directory: $source_path"
      root=${source_path%/}
      ;;
    archive)
      [[ -f $source_path ]] || die 1 "capture archive is not a file: $source_path"
      local decompress=
      case ${source_path,,} in
        *.tar.gz|*.tgz) decompress=-z ;;
        *.tar.zst|*.tar.zstd) decompress=--zstd ;;
        *.tar) decompress= ;;
        *) die 1 "unsupported archive suffix: $source_path" ;;
      esac
      command -v tar >/dev/null || die 3 'tar is required for --archive'
      if [[ $decompress == --zstd ]]; then
        command -v zstd >/dev/null || die 3 'zstd is required for .tar.zst archives'
        # GNU tar 1.35 supports --zstd; keep the explicit decompressor otherwise.
        if ! tar --help 2>/dev/null | grep -q -- '--zstd'; then
          decompress=--use-compress-program=zstd
        fi
      fi
      # Reject traversal, absolute members and non-regular members before
      # extracting anything.
      local members
      members=$(tar -t $decompress -f "$source_path") ||
        die 1 "archive listing failed: $source_path"
      [[ -n $members ]] || die 1 "archive is empty: $source_path"
      local member
      while IFS= read -r member; do
        [[ -n $member ]] || die 1 'archive contains an empty member name'
        case $member in
          /*) die 1 "archive member is absolute: $member" ;;
        esac
        case "/$member/" in
          */../*) die 1 "archive member escapes the root: $member" ;;
        esac
      done <<<"$members"
      local listing
      listing=$(tar -tv $decompress -f "$source_path") ||
        die 1 "archive detail listing failed: $source_path"
      if printf '%s\n' "$listing" | grep -q '^[^d-]'; then
        die 1 'archive contains a non-regular, non-directory member'
      fi
      workdir=$(mktemp -d) || die 1 'cannot create a temporary directory'
      tar -x $decompress -f "$source_path" -C "$workdir" \
        --no-same-owner --no-same-permissions ||
        die 1 "archive extraction failed: $source_path"
      root=$workdir
      # Allow a single top-level directory inside the archive.
      if [[ ! -d $root/metadata ]]; then
        local entries=()
        mapfile -t entries < <(find "$root" -mindepth 1 -maxdepth 1)
        if ((${#entries[@]} == 1)) && [[ -d ${entries[0]} ]]; then
          root=${entries[0]}
        fi
      fi
      ;;
    *)
      die 2 "unknown source kind: $kind"
      ;;
  esac
}

root=
resolve_root

for tool in cargo sha256sum; do
  command -v "$tool" >/dev/null || die 3 "$tool is required on this host"
done
python=${PYTHON:-python3}
command -v "$python" >/dev/null || die 3 'python3 is required for the capture-set checks'

# Structural and self-consistency checks. Any deviation is a failure, never a
# skip: a partial or stitched set must not reach the gates.
"$python" - "$root" <<'PY'
import hashlib
import json
import os
import sys
from pathlib import Path

root = Path(sys.argv[1])
problems = []

LAYERS = {
    'pass0': list(range(0, 18)),
    'repeat1': list(range(6, 18)),
    'repeat2': list(range(6, 18)),
}
FILES = ('static-report.json', 'expert-report.json', 'precache.tsv',
         'attention-to-depth.tsv', 'final.tsv')


def fail(msg):
    problems.append(msg)


def load_json(path):
    try:
        return json.loads(path.read_bytes())
    except (OSError, json.JSONDecodeError) as exc:
        fail(f'{path.relative_to(root)}: unreadable JSON ({exc})')
        return None


meta = root / 'metadata' / 'sq10'
for name in ('header.json', 'header.bin', 'section0.bin', 'section3.bin'):
    path = meta / name
    if not path.is_file():
        fail(f'metadata/sq10/{name}: missing')
    elif path.stat().st_size == 0:
        fail(f'metadata/sq10/{name}: empty')

header = load_json(meta / 'header.json') if (meta / 'header.json').is_file() else None
if header is not None:
    sections = header.get('sections')
    if not isinstance(sections, list) or len(sections) < 4:
        fail('metadata/sq10/header.json: expected at least four sections')
    elif not all(isinstance(s, dict) and isinstance(s.get('offset'), int)
                 for s in sections):
        fail('metadata/sq10/header.json: sections need integer offsets')
    if not isinstance(header.get('size'), int):
        fail('metadata/sq10/header.json: size must be an integer')

checked = 0
for group, layers in LAYERS.items():
    for layer in layers:
        directory = root / group / f'L{layer:02d}'
        if not directory.is_dir():
            fail(f'{group}/L{layer:02d}: missing layer directory')
            continue
        for name in FILES:
            path = directory / name
            if not path.is_file():
                fail(f'{group}/L{layer:02d}/{name}: missing')
            elif path.stat().st_size == 0:
                fail(f'{group}/L{layer:02d}/{name}: empty')
        ranges = directory / 'ranges'
        if not ranges.is_dir():
            fail(f'{group}/L{layer:02d}/ranges: missing')
            continue
        if not any(p.is_file() and p.suffix == '.bin' for p in ranges.iterdir()):
            fail(f'{group}/L{layer:02d}/ranges: no range payloads')
        for report_name in ('static-report.json', 'expert-report.json'):
            report_path = directory / report_name
            if not report_path.is_file():
                continue
            report = load_json(report_path)
            if report is None:
                continue
            where = f'{group}/L{layer:02d}/{report_name}'
            if report.get('pack') != 'sq10':
                fail(f"{where}: pack is {report.get('pack')!r}, expected 'sq10'")
            if report.get('layer') != layer:
                fail(f"{where}: layer is {report.get('layer')!r}, expected {layer}")
            rows = report.get('static_spans' if report_name.startswith('static')
                              else 'expert_bodies')
            if not isinstance(rows, list) or not rows:
                fail(f'{where}: no span rows')
                continue
            for row in rows:
                try:
                    at = int(row['at'])
                    length = int(row['bytes'])
                    digest = str(row['sha256'])
                except (KeyError, TypeError, ValueError):
                    fail(f'{where}: malformed span row {row!r}')
                    continue
                payload = ranges / f'{at}.bin'
                if not payload.is_file():
                    fail(f'{where}: ranges/{at}.bin is missing')
                    continue
                data = payload.read_bytes()
                if len(data) != length:
                    fail(f'{group}/L{layer:02d}/ranges/{at}.bin: '
                         f'{len(data)} bytes, report says {length}')
                    continue
                if hashlib.sha256(data).hexdigest() != digest:
                    fail(f'{group}/L{layer:02d}/ranges/{at}.bin: '
                         'sha256 does not match its report row')
                checked += 1

if problems:
    print(f'capture set rejected ({len(problems)} problem(s)):', file=sys.stderr)
    for problem in problems[:40]:
        print(f'  - {problem}', file=sys.stderr)
    if len(problems) > 40:
        print(f'  ... {len(problems) - 40} more', file=sys.stderr)
    sys.exit(1)

print(f'capture set preflight OK: metadata/sq10, 42 layer directories, '
      f'{checked} report spans match their payload length and sha256')
PY

if [[ $mode == preflight ]]; then
  printf 'preflight: OK — capture set is structurally complete; gates not run\n'
  printf 'preflight: this is not a gate pass\n'
  exit 0
fi

# Wire the documented root to the environment variables the pinned gates read.
export INKLING_NATIVE_METADATA="$root/metadata"
export INKLING_NATIVE_FIRST_LOCAL_VISIT="$root/pass0/L00"
export INKLING_NATIVE_SECOND_LOCAL_VISIT="$root/pass0/L01"
export INKLING_NATIVE_LATER_LOCAL_VISITS="$root/pass0"
export INKLING_NATIVE_FIRST_GLOBAL_VISIT="$root/pass0/L05"
export INKLING_NATIVE_FIRST_CORE_VISIT="$root/pass0/L06"
export INKLING_NATIVE_FIRST_CORE_BLOCK_CONTINUATION="$root/pass0"
export INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION="$root/pass0"
export INKLING_NATIVE_FIRST_REPEAT="$root/repeat1/L06"
export INKLING_NATIVE_FIRST_REPEAT_BLOCK="$root/repeat1"
export INKLING_NATIVE_FIRST_REPEAT_PASS="$root/repeat1"
export INKLING_NATIVE_SECOND_REPEAT="$root/repeat2/L06"
export INKLING_NATIVE_SECOND_REPEAT_PASS="$root/repeat2"

cd -- "$(dirname -- "$SELF")/.."
export PYTHONDONTWRITEBYTECODE=1

printf 'running %d pinned repeated-L6 gates\n' "$EXPECTED_TESTS"
log=
if [[ -n ${TMPDIR:-} ]]; then
  log=$(mktemp -p "${TMPDIR}" repeat-l6-gate.XXXXXX.log)
else
  log=$(mktemp repeat-l6-gate.XXXXXX.log)
fi
trap 'cleanup; rm -f -- "$log"' EXIT

status=0
cargo test --release --locked --features strata-native-index --lib -- \
  --ignored --test-threads=1 repeat 2>&1 | tee "$log" || status=$?

if ((status != 0)); then
  grep -E '^(test |failures:|thread )' "$log" | head -40 >&2 || true
  printf 'FAIL: gate run exited %d\n' "$status" >&2
  exit 1
fi

# A filtered run that matches nothing still exits zero; require the exact
# number of pinned gates to have actually executed and passed.
if ! grep -qF "$EXPECTED_PASSED" "$log"; then
  printf 'FAIL: expected "%s" in the gate output\n' "$EXPECTED_PASSED" >&2
  grep -E '^test result:' "$log" >&2 || printf 'no test result line\n' >&2
  exit 1
fi
if grep -q 'FAILED\|panicked' "$log"; then
  printf 'FAIL: gate output reports a failure\n' >&2
  exit 1
fi

printf 'PASS: %d repeated-L6 capture gates passed against %s\n' \
  "$EXPECTED_TESTS" "$root"
