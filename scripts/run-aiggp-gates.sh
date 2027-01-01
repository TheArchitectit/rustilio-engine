#!/usr/bin/env bash
# spec: gate-wire-01, gate-wire-02, gate-wire-03, gate-wire-05, ops-sha-01, ops-sha-03
# run-aiggp-gates.sh - run the full AIGGP gate suite (schema aiggp-gate-suite/v1)
# against this repository, locally, under the uniform contract (gate-wire-01..03):
# every gate ends with a "gate-report: <name> <result> - <N> checked; ..." line,
# and a gate that cannot run reports NOT_RUN with a named reason - never a silent
# drop (gate-wire-03). Exit 0 = every gate OK or honest NOT_RUN; 1 = a gate FAILed;
# 2 = usage/config error (framework absent, bad repository path).
#
# The suite is DATA at $DEVGATE_ROOT/.guardrails/openspec-gate-suite.json and its
# gate list is read from there when present. DEVGATE_ROOT points at an AIGGP
# framework checkout; the default is $REPO/.devgate (the untracked overlay,
# PREVENT-SUB-001). No framework there = all 31 gates NOT_RUN, named reason.
#
# REPO defaults to this script's git toplevel. AIGGP_REPO overrides it, for the
# handoff case where this copy of the script sits outside the checkout that owns
# the overlay: AIGGP_REPO=/path/to/checkout DEVGATE_ROOT=/path/to/checkout/.devgate
#
# Invocation adjustments (the suite's literal args target DevGate's own tree):
#  * explicit --repo/--root "$REPO" is added wherever the tool takes one, so the
#    gate evaluates this repository rather than the framework checkout. Where the
#    suite already passes "." the substitution is equivalent (cwd is $REPO).
#  * baseline-ownership runs against DEVGATE_ROOT: it checks the BUNDLED baseline
#    data files, which live under .devgate/.guardrails (its default, cwd there).
#  * silent-success runs from DEVGATE_ROOT (it reads the bundled rules/allowlist
#    there) with SILENT_SUCCESS_SCAN_ROOT=$REPO so the scan target is this repo.
#  * not-run-monitor runs LAST: this run emits a gate-fleet.tsv row for every
#    NOT_RUN gate it observed (name, result, exit, reason) and the monitor reads
#    that fresh report instead of a stale fleet file.
#  * boundary: runs against the declared product-tiers boundary
#    (fleet-manager/manifest.json, BSD-3-Clause per D-REV-7); no skip.
#  * secret-scan: NOT_RUN when gitleaks is not on PATH (named reason).
#  * topology-hygiene: runs the framework gate in --suite mode with the deny-list
#    outside the tree (TOPOLOGY_DENYLIST). No list is NOT_RUN with a named
#    blocker; a list that is named but broken is FAIL, not NOT_RUN.
#  * openspec-validate: the suite's openspec-validate.sh is not shipped; run the
#    openspec CLI (validate --all --strict) when on PATH, else NOT_RUN.
#  * rules-check, negative-controls, proof-negative-control, id-inventory are
#    framework-rooted by design (they evaluate the framework's own rules/fixtures/
#    spec tree); they get no repo flag because the tools have none.
#  * exit 3 from a gate, or exit 2 (usage/config) with no report line, becomes
#    NOT_RUN with the gate's own message as the named reason.
#  * allowlist-health is run literally: it fails closed when this repository ships
#    no .guardrails/silent-success-allowlist.json - an honest result, not a skip.
#  * pattern-scan, semantic-scan, regression and failure-registry have no repo
#    switch (they resolve the project by framework layout). When DEVGATE_ROOT is
#    not $REPO/.devgate they report NOT_RUN rather than scanning another tree.
#
# Writes nothing into the repository. Per-gate stdout, the summary and the fleet
# report live in a fresh /tmp directory.

set -uo pipefail

SELF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ -n "${AIGGP_REPO:-}" ]; then
    REPO="$AIGGP_REPO"
else
    REPO="$(git -C "$SELF" rev-parse --show-toplevel 2>/dev/null || true)"
    [ -n "$REPO" ] || REPO="$(cd "$SELF/.." && pwd)"
fi
if ! REPO="$(cd "$REPO" 2>/dev/null && pwd)"; then
    echo "run-aiggp-gates: usage: not a directory: ${AIGGP_REPO:-$SELF}" >&2
    exit 2
fi
# Every gate and the gate-report subject commitment resolve from the process
# CWD, not --repo: run the whole suite with CWD at the repository root so the
# report layer scopes the tree the gates actually evaluate. A wrong cwd yields
# "evaluated zero inputs" or "the subject commitment is unavailable".
cd "$REPO" || { echo "run-aiggp-gates: cannot cd to REPO=$REPO" >&2; exit 2; }
DEVGATE_ROOT="${DEVGATE_ROOT:-$REPO/.devgate}"
# Canonicalize like REPO: a relative DEVGATE_ROOT (the documented local form is
# DEVGATE_ROOT=.devgate) breaks every gate that runs with its cwd inside the
# framework checkout, because SCRIPTS then resolves as .devgate/.devgate/...
# against that cwd ("No such file or directory" / "evaluated zero inputs").
if ! DEVGATE_ROOT="$(cd "$DEVGATE_ROOT" 2>/dev/null && pwd)"; then
    echo "run-aiggp-gates: usage: not a directory: DEVGATE_ROOT=${DEVGATE_ROOT}" >&2
    exit 2
fi
REPORTER="$DEVGATE_ROOT/scripts/gate_report.py"
SUITE="$DEVGATE_ROOT/.guardrails/openspec-gate-suite.json"
SCRIPTS="$DEVGATE_ROOT/scripts"

DEFAULT_GATES=(pattern-scan semantic-scan secret-scan topology-hygiene
    silent-success regression
    artifact-hygiene baseline-ownership boundary charset corruption encoding
    exec-bits manifest-join version-truth failure-registry not-run-monitor
    negative-controls rules-check allowlist-health evidence-claim proof-gate
    proof-negative-control traceability spec-state spec-index gap-scan
    id-inventory checksums completion-audit openspec-validate)
GATE_IDS=("${DEFAULT_GATES[@]}")
# Repo-local gate (AIGGP upstream candidate, like slice_ledger.py claim-ledger): the
# compiler-warnings gate is proven in this repository first and moves to the
# framework's suite once it earns its place. It scans the rustc, clippy and
# rustdoc diagnostics across the feature profiles CI does not enforce.
# Appended before the framework check so the absent-framework path below names
# it too: a gate this script owns must never be dropped from the report
# (gate-wire-03).
GATE_IDS+=(rust-warnings)

DASH=$(printf '\342\200\224')   # em dash, ASCII source (charset gate scans .sh)
FAILED=0

not_run_all() {  # reason
    local id
    for id in "${GATE_IDS[@]}"; do
        printf 'gate-report: %s NOT_RUN %s 0 checked; %s (subject sha256:none-declared, standard sha256:none-declared)\n' \
            "$id" "$DASH" "$1"
    done
}

if [ ! -d "$DEVGATE_ROOT" ] || [ ! -f "$REPORTER" ]; then
    echo "run-aiggp-gates: AIGGP framework checkout not found at DEVGATE_ROOT=$DEVGATE_ROOT" >&2
    echo "  the suite ships in the untracked .devgate overlay (PREVENT-SUB-001); clone AIGGP there or set DEVGATE_ROOT." >&2
    not_run_all "AIGGP framework checkout absent at DEVGATE_ROOT (the suite is in the untracked overlay; PREVENT-SUB-001)"
    exit 2
fi

if [ -f "$SUITE" ]; then
    mapfile -t GATE_IDS < <(python3 -c 'import json,sys; print("\n".join(g["id"] for g in json.load(open(sys.argv[1]))["gates"]))' "$SUITE" 2>/dev/null)
    if [ "${#GATE_IDS[@]}" -eq 0 ]; then
        echo "run-aiggp-gates: could not read $SUITE; using the built-in 31-gate list" >&2
        GATE_IDS=("${DEFAULT_GATES[@]}")
    elif [ "${#GATE_IDS[@]}" -ne 31 ]; then
        echo "run-aiggp-gates: note: suite declares ${#GATE_IDS[@]} gates (this script expects 31)" >&2
    fi
    # The mapfile replaced the list, so the repo-local gate appended above is
    # re-added here; the suite does not carry it yet.
    GATE_IDS+=(rust-warnings)
fi

# pattern-scan, semantic-scan, regression and failure-registry derive their
# project root from the framework layout (projectRootFor/project_root_for), with
# no --repo switch. If DEVGATE_ROOT is not REPO/.devgate they would evaluate
# the OTHER checkout, so they report NOT_RUN instead of a wrong-tree green.
LAYOUT_REPO="$(cd "$DEVGATE_ROOT/.." && pwd)"
MISMATCH=0
if [ "$LAYOUT_REPO" != "$REPO" ]; then
    MISMATCH=1
    echo "run-aiggp-gates: note: DEVGATE_ROOT is not REPO/.devgate; the four layout-rooted scanners cannot be aimed at REPO and will report NOT_RUN (set AIGGP_REPO=$LAYOUT_REPO to run them against that checkout)." >&2
fi

LOGDIR="$(mktemp -d "${TMPDIR:-/tmp}/aiggp-gates.XXXXXX")" || exit 2
SUMMARY="$LOGDIR/summary.tsv"
FLEET="$LOGDIR/gate-fleet.tsv"
export DEVGATE_PROJECT_ROOT="$REPO"   # gates that resolve the project via gate_common
: > "$SUMMARY"

record() { printf '%s\t%s\t%s\t%s\n' "$1" "$2" "${3:--}" "${4:--}" >> "$SUMMARY"; }

emit_report() {  # name result [checked] [details] [standard]
    local -a a=(--name "$1" --result "$2" --subject-tree --root "$REPO")
    [ -n "${3:-}" ] && a+=(--checked "$3")
    [ -n "${4:-}" ] && a+=(--details "$4")
    [ -n "${5:-}" ] && a+=(--standard "$5")
    python3 "$REPORTER" "${a[@]}"
}

parse_report() {  # file -> R_NAME R_RESULT R_CHECKED R_LINE (last gate-report line)
    R_NAME=""; R_RESULT=""; R_CHECKED=""
    R_LINE="$(grep -E '^gate-report: ' "$1" | tail -n 1 || true)"
    if [ -n "$R_LINE" ] && [[ "$R_LINE" =~ ^gate-report:[[:space:]](.*)[[:space:]](OK|FAIL|NOT_RUN)[[:space:]] ]]; then
        R_NAME="${BASH_REMATCH[1]}"; R_RESULT="${BASH_REMATCH[2]}"
        R_CHECKED="$(printf '%s\n' "$R_LINE" | sed -nE 's/.* ([0-9]+) checked.*/\1/p' | head -n 1)"
    fi
}

run_one() {  # id cwd standard checked_regex cmd...
    local id="$1" dir="$2" standard="$3" cre="$4"; shift 4
    local out="$LOGDIR/$id.log" rc result checked details line
    ( cd "$dir" && "$@" ) 2>&1 | tee "$out"
    rc=${PIPESTATUS[0]}
    parse_report "$out"
    if [ -n "$R_RESULT" ]; then
        result="$R_RESULT"; checked="$R_CHECKED"; line="$R_LINE"
    else
        case "$rc" in 0) result=OK ;; 1) result=FAIL ;; *) result=NOT_RUN ;; esac
        checked=""
        [ -n "$cre" ] && checked="$(sed -nE "$cre" "$out" | tail -n 1)"
        details=""
        if [ "$result" = NOT_RUN ]; then
            details="$(grep -v '^[[:space:]]*$' "$out" | tail -n 1)"
            [ -n "$details" ] || details="gate exited $rc without naming a reason"
            [ "$rc" = 2 ] && details="gate exited 2 (usage/config): $details"
        fi
        emit_report "$id" "$result" "$checked" "$details" "$standard"
        line="${details:-gate exited $rc}"
    fi
    if [ "$result" = NOT_RUN ]; then
        # The fleet reason is the gate's own explanation, not its report line:
        # not-run-monitor requires a NOT_RUN row to NAME its blocker.
        local reason
        reason="$(grep -v '^gate-report: ' "$out" | grep -E 'NOT_RUN|NOT RUN|not run|cannot be verified|nothing scanned|empty scan|missing|absent' | tail -n 1)"
        [ -n "$reason" ] || reason="$line"
        line="$reason"
    fi
    record "$id" "$result" "$checked" "$line"
    [ "$result" = FAIL ] && FAILED=$((FAILED + 1))
    return 0
}

skip_gate() {  # id reason standard
    emit_report "$1" NOT_RUN 0 "$2" "$3"
    record "$1" NOT_RUN 0 "$2"
}

for id in "${GATE_IDS[@]}"; do
    [ "$id" = not-run-monitor ] && continue
    echo; echo "== gate: $id"
    case "$id" in
        pattern-scan|semantic-scan|regression|failure-registry)
            if [ "$MISMATCH" = 1 ]; then
                skip_gate "$id" "layout-rooted scanner (project root resolves to $LAYOUT_REPO, not REPO $REPO; set AIGGP_REPO to the checkout that owns the overlay)" ""
                continue
            fi ;;
    esac
    case "$id" in
        pattern-scan) run_one "$id" "$REPO" "$SCRIPTS/guardrails-scan.mjs" "" node "$SCRIPTS/guardrails-scan.mjs" ;;
        semantic-scan) run_one "$id" "$REPO" "$SCRIPTS/semantic-scan.mjs" "" node "$SCRIPTS/semantic-scan.mjs" ;;
        secret-scan)
            if command -v gitleaks >/dev/null 2>&1; then
                run_one "$id" "$REPO" "$SCRIPTS/secret-scan.sh" "" bash "$SCRIPTS/secret-scan.sh" --repo "$REPO" --tree
            else
                skip_gate "$id" "gitleaks pinned release not installed" "$SCRIPTS/secret-scan.sh"
            fi ;;
        topology-hygiene)
            # exit 2 (unusable list) has no report line; map it to FAIL.
            run_one "$id" "$REPO" "$SCRIPTS/topology_hygiene.py" "" env TOPOLOGY_EXTERNAL_ONLY=1 \
                bash -c 'python3 -B "$1" --repo "$2" --tree --suite; rc=$?; [ "$rc" -eq 2 ] && rc=1; exit "$rc"' \
                _ "$SCRIPTS/topology_hygiene.py" "$REPO" ;;
        silent-success) run_one "$id" "$DEVGATE_ROOT" "$SCRIPTS/silent-success-scan.sh" "" env SILENT_SUCCESS_SCAN_ROOT="$REPO" bash "$SCRIPTS/silent-success-scan.sh" ;;
        regression) run_one "$id" "$REPO" "$SCRIPTS/regression_check.py" "" python3 "$SCRIPTS/regression_check.py" --all ;;
        artifact-hygiene) run_one "$id" "$REPO" "$SCRIPTS/artifact_hygiene.py" "" python3 "$SCRIPTS/artifact_hygiene.py" --repo "$REPO" --audit ;;
        baseline-ownership) run_one "$id" "$DEVGATE_ROOT" "$SCRIPTS/baseline_ownership_check.py" "" python3 "$SCRIPTS/baseline_ownership_check.py" ;;
        boundary) run_one "$id" "$REPO" "$SCRIPTS/check_boundary.py" "" python3 "$SCRIPTS/check_boundary.py" --repo "$REPO" ;;
        charset) run_one "$id" "$REPO" "$SCRIPTS/check_charset.py" "" python3 "$SCRIPTS/check_charset.py" --repo "$REPO" ;;
        corruption) run_one "$id" "$REPO" "$SCRIPTS/check_corruption.py" "" python3 "$SCRIPTS/check_corruption.py" --repo "$REPO" ;;
        encoding) run_one "$id" "$REPO" "$SCRIPTS/check_encoding.py" "" python3 "$SCRIPTS/check_encoding.py" --repo "$REPO" ;;
        exec-bits) run_one "$id" "$REPO" "$SCRIPTS/check_exec_bits.py" "" python3 "$SCRIPTS/check_exec_bits.py" --repo "$REPO" ;;
        manifest-join) run_one "$id" "$REPO" "$SCRIPTS/check_manifest_join.py" "" python3 "$SCRIPTS/check_manifest_join.py" --repo "$REPO" ;;
        version-truth) run_one "$id" "$REPO" "$SCRIPTS/check_version_truth.py" "" python3 "$SCRIPTS/check_version_truth.py" --repo "$REPO" ;;
        failure-registry) run_one "$id" "$REPO" "$SCRIPTS/failure_registry_check.py" "" python3 "$SCRIPTS/failure_registry_check.py" ;;
        negative-controls) run_one "$id" "$DEVGATE_ROOT" "$SCRIPTS/negative_controls.py" "" python3 "$SCRIPTS/negative_controls.py" ;;
        rules-check) run_one "$id" "$DEVGATE_ROOT" "$SCRIPTS/rules_check.py" "" python3 "$SCRIPTS/rules_check.py" ;;
        allowlist-health) run_one "$id" "$REPO" "$SCRIPTS/allowlist_health.py" "" python3 "$SCRIPTS/allowlist_health.py" ;;
        evidence-claim) run_one "$id" "$REPO" "$SCRIPTS/evidence_claim_check.py" "" python3 "$SCRIPTS/evidence_claim_check.py" --root "$REPO" --allow docs/evidence-claim-allowlist.txt ;;
        proof-gate) run_one "$id" "$REPO" "$SCRIPTS/openspec_proof_gate.py" "" python3 "$SCRIPTS/openspec_proof_gate.py" --root "$REPO" --check ;;
        proof-negative-control) run_one "$id" "$DEVGATE_ROOT" "$SCRIPTS/openspec-proof-negative-control.sh" "" bash "$SCRIPTS/openspec-proof-negative-control.sh" ;;
        traceability) run_one "$id" "$REPO" "$SCRIPTS/spec_traceability.py" "" python3 "$SCRIPTS/spec_traceability.py" --root "$REPO" ;;
        spec-state) run_one "$id" "$REPO" "$SCRIPTS/spec_state_gate.py" "" python3 "$SCRIPTS/spec_state_gate.py" --repo "$REPO" ;;
        spec-index) run_one "$id" "$REPO" "$SCRIPTS/spec_index.py" "" python3 "$SCRIPTS/spec_index.py" --repo "$REPO" --check ;;
        gap-scan) run_one "$id" "$REPO" "$SCRIPTS/spec_gap_scan.py" "" python3 "$SCRIPTS/spec_gap_scan.py" --root "$REPO" ;;
        id-inventory) run_one "$id" "$DEVGATE_ROOT" "$SCRIPTS/spec_id_inventory.py" "" python3 "$SCRIPTS/spec_id_inventory.py" ;;
        rust-warnings) run_one "$id" "$REPO" "$REPO/scripts/gate-rust-warnings.py" "" \
            python3 "$REPO/scripts/gate-rust-warnings.py" --repo "$REPO" --reporter "$REPORTER" ;;
        checksums) run_one "$id" "$REPO" "$SCRIPTS/gen-checksums.py" "" python3 "$SCRIPTS/gen-checksums.py" verify --repo "$REPO" ;;
        completion-audit) run_one "$id" "$REPO" "$SCRIPTS/implementation_audit.py" \
            's/.*implementation-audit: ([0-9]+) requirement.*/\1/p' python3 "$SCRIPTS/implementation_audit.py" --root "$REPO" --report ;;
        openspec-validate)
            if command -v openspec >/dev/null 2>&1; then
                run_one "$id" "$REPO" "$(command -v openspec)" \
                    's/.*\(([0-9]+) items\).*/\1/p' openspec validate --all --strict
            else
                skip_gate "$id" "openspec CLI absent" ""
            fi ;;
        *) skip_gate "$id" "no runner rule in this script for this suite gate (the suite grew a gate)" "" ;;
    esac
done

# The fleet report this run emits for not_run_monitor.py: one TSV row per
# NOT_RUN gate, name<TAB>result<TAB>exit<TAB>reason (docs/NOT-RUN.md). A gate's
# own report line cannot be scraped from a shared log because a gate that spawns
# other gates (negative-controls) would inject their lines too.
while IFS=$'\t' read -r gid gres gchk gnote; do
    [ "$gres" = NOT_RUN ] && printf '%s\tNOT_RUN\t\t%s\n' "$gid" "$gnote"
done < "$SUMMARY" > "$FLEET"

echo; echo "== gate: not-run-monitor"
out="$LOGDIR/not-run-monitor.log"
( cd "$REPO" && python3 "$SCRIPTS/not_run_monitor.py" --report "$FLEET" ) 2>&1 | tee "$out"
rc=${PIPESTATUS[0]}
rows=$(grep -c '^[^#].*	NOT_RUN	' "$FLEET" || true)
result=NOT_RUN; details=""
case "$rc" in
    0) result=OK ;;
    1) result=FAIL; details="a NOT_RUN row carries no reason (see $out)" ;;
    3) details="the run produced zero NOT_RUN/SKIP rows - the monitor evaluated nothing (not-run-03)" ;;
    *) details="the monitor could not read the fleet report $FLEET (exit $rc)" ;;
esac
emit_report "not-run-monitor" "$result" "$rows" "$details" "$SCRIPTS/not_run_monitor.py"
record "not-run-monitor" "$result" "$rows" "${details:-$(tail -n 1 "$out")}"
[ "$result" = FAIL ] && FAILED=$((FAILED + 1))

echo; echo "== AIGGP gate suite summary (subject: $REPO)"
printf '%-26s %-8s %-8s %s\n' id result checked note
while IFS=$'\t' read -r gid gres gchk gnote; do
    printf '%-26s %-8s %-8s %s\n' "$gid" "$gres" "${gchk:--}" "${gnote:0:150}"
done < "$SUMMARY"
awk -F'\t' '{n[$2]++} END {printf "totals: %d OK, %d FAIL, %d NOT_RUN\n", n["OK"]+0, n["FAIL"]+0, n["NOT_RUN"]+0}' "$SUMMARY"
echo "fleet report: $FLEET"
echo "per-gate output: $LOGDIR"

[ "$FAILED" -gt 0 ] && exit 1
exit 0
