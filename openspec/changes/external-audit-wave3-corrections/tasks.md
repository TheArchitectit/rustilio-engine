# Tasks

All eight boxes are checked by the post-commit independent audit of `b0ea8a6`.

## Product-plan validator (AUD-04)

- [x] Add the overlay-present scenario to the requirement "The definition of done counts tracked gate inputs only" in `openspec/changes/product-evidence/specs/gate-integrity/spec.md`: an overlay run that is present is local supplementary evidence, outside the definition-of-done inventory, and cannot upgrade a tracked `NOT_RUN` or `FAIL`. Evidence needed: inspected.

## Prevention rule (AUD-05)

- [x] Replace the `PREVENT-DRV-004` pattern with the flagless portable form `-----BEGIN [A-Z ]*PRIVATE KEY-----|\b[Aa][Kk][Ii][Aa][0-9A-Z]{16}\b`. Evidence needed: measured (`re.compile` succeeds; the new prevention test is red on the old string and green on this one).
- [x] Add a test to `tests/test_prevention.py` that compiles `pattern` and `forbidden_context` for every enabled rule in `.guardrails/prevention-rules/pattern-rules.json` and names the failing `rule_id`. Evidence needed: measured (fails naming PREVENT-DRV-004 before the fix, passes after).

## Secret scan (AUD-06)

- [x] Add a root `.gitleaks.toml` extending the default rules, with allowlist entries scoped to `scripts/qwen36-chat-oracle.py`, `scripts/qwen36-head-oracle.py` and `scripts/smollm2-oracle.py` that match only the 64-lowercase-hex digest class. Evidence needed: inspected (TOML parse and rule review); the tool run stays `NOT_RUN` — gitleaks is not installed (gate #3 blocker). (The audit's fourth cited path, `scripts/bench-smollm2-cpu.sh`, never existed in this history and its entry was removed by the post-commit audit.)

## Registration and rebuild

- [x] Register `external-audit-wave3-corrections` in the `openspec/SPRINTS.md` active-changes table and add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`. Evidence needed: inspected.
- [x] Regenerate `openspec/INDEX.md` and confirm `python3 -B scripts/check-product-plan.py` exits 0. Evidence needed: measured.

## Validation

- [x] `python3 -B tests/test_prevention.py` and the new test pass together. Evidence needed: measured.
- [x] `python3 -B tests/test_release.py` unchanged and green (window still under the limit). Evidence needed: measured.

## Follow-up: the two driver rules inline (?i) had silenced (2026-12-26)

- [x] Rewrite only the three `PREVENT-DRV-002` `pattern`, `PREVENT-DRV-002` `forbidden_context` and `PREVENT-DRV-003` `pattern` strings in `.guardrails/prevention-rules/pattern-rules.json` from inline `(?i)` to explicit `[Aa]` classes (the flagless form `PREVENT-DRV-004` already carries), preserving every alternative, word boundary and the allow_note. Evidence needed: measured.
- [x] Extend `rule_regex_errors()` in `tests/test_prevention.py` so every enabled `pattern`/`forbidden_context` rule is also compiled with Node's `RegExp` through `subprocess` (fail closed when node is absent, keeping the Python compile), and pin the rewritten alternatives plus lowercase and MIXED-case samples with a negative sample. Evidence needed: measured.
- [x] Add `condition = "AND"` to the `.gitleaks.toml` `[[allowlists]]` table so the 64-hex regex AND the path glob must both match. Evidence needed: inspected; the gitleaks run stays `NOT_RUN` (binary absent).

## Notes

No Rust, no cargo, no device, driver, model or download action; PR #4 is not
merged or commented on. This wave does not remove the AUD-03, AUD-07/AUD-12 or
AUD-10 work from their owners.

- 2026-12-26 — post-commit audit of `b0ea8a6` (single ticks writer; typed
  Sonnet auditor/reviewer/writer agents). Ticked all eight rows: AUD-04
  scenario present and `python3 -B scripts/check-product-plan.py` exit 0
  tree-wide; AUD-05 pattern compiles and the compile-every-enabled-rule test
  is red naming `PREVENT-DRV-004` on the old string and green on the new;
  AUD-06 TOML parses and the tool run stays `NOT_RUN`; registration, INDEX and
  both validation runs green (`test_prevention.py` PASS, `test_release.py` 34
  tests OK). The audit found one false statement this commit introduced: the
  fourth allowlist path `scripts/bench-smollm2-cpu.sh` never existed in this
  repository's history, so its entry, the "four scripts" wording and the
  design sentence were corrected here, and the commit message's matching
  sentence is left as published with this note as the correction. The
  "six findings" count is `UNVERIFIED` while gitleaks is absent. Gates at
  `b0ea8a6`: check-release PASS count=2 limit=5; checksums 77/77; proof gate
  29/62 with the expected 34 failures (ledger restored byte-identical after
  `--build`); spec-index OK; version truth OK; regression check 0 over limit
  and 0 scope gaps; D-REV-1 sweep zero hits.
- 2026-12-26 — dead-driver-rule correction (role agent; no box above is
  ticked — the commit is not landed and the post-commit audit owns ticks). A
  rule `pattern` carrying inline `(?i)` throws `Invalid group` in Node's
  `RegExp`, and `guardrails-scan.mjs` swallows the compile error in its
  per-line `catch`, so `PREVENT-DRV-002` and `PREVENT-DRV-003` were silently
  inert; Python `re.compile` accepts `(?i)`, so this suite stayed green.
  Rewrote only the three strings to the same case-expanded alternatives:
  DRV-002 `pattern` `(?i)\b(fully supported|…)\b` → `\b([Ff][Uu][Ll][Ll][Yy]
  [Ss]…|…)\b`; DRV-002 `forbidden_context` `(?i)(NOT[ _]RUN|…)` →
  `([Nn][Oo][Tt][ _][Rr][Uu][Nn]|…)`; DRV-003 `pattern`
  `(?i)(<the installer binary's name>|…)` → `([Nn][Vv][Ii][Dd][Ii][Aa]-…|…)`,
  allow_note kept. The original string is described rather than quoted: its
  literal text is what the pattern itself matches, so quoting it here made
  `regression_check --pre-commit` fire the rule against this paragraph.
  Evidence measured on the working tree off
  `c8c7bc9d59ddc2d803cfdadebddc32e978d1a1d3`: JSON parse OK; a node loop over
  the rule file reports `compiled_fields=5 failures=0`; node sample loop
  matches every positive sample including lowercase and MIXED-case variants
  and reports no match for `verified the checksum`; `python3 -B
  tests/test_prevention.py` prints `PASS prevention gate: rows=1
  named_tests=1 registry=AIGGP append_only=clean`; `python3 -B -m unittest
  tests.test_prevention` reports `Ran 11 tests` `OK` (pytest is absent on this
  host); `python3 -B -c 'import tomllib; tomllib.load(open(".gitleaks.toml",
  "rb"))'` parses and the allowlist reads `condition = "AND"`. gitleaks is NOT
  installed, so its verification is `NOT_RUN` and no gitleaks run is claimed.
  Predecessors cited in full: external-audit commit
  `4a0b1b56b0403ec96582bc88dd96582afcee4ea9`, post-commit audit
  `b0ea8a6bf6d6fc1b77a102087db1ad1ab83dcee8`.

- 2026-12-26 — post-commit audit of `92f1e6e` (the dead-driver-rule wave), 19
  findings raised and all 19 confirmed. The audit's tick pass adjudicated the
  three follow-up rows above and this record's commit carries those ticks. The
  confirmed findings and their corrections, all landed here:
  - **The compile guard never ran in the gate (HIGH).** `rule_regex_errors`
    was called only from a unittest class; the enforced entry point
    `run_gate` — the one `scripts/check-release.py` invokes — never called it,
    so a reintroduced inline `(?i)` still printed a PASS gate line. `run_gate`
    now calls `pattern_rule_gate_errors(root)`, which is a gate failure naming
    the rule when either engine cannot compile it, a fail-closed gate failure
    when the rules file cannot be read or parsed, and a no-op only when the
    tree carries no overlay rules file. Measured: with `PREVENT-DRV-002`'s
    pattern temporarily restored to `(?i)…`, `python3 -B
    tests/test_prevention.py` exits 1 with "PREVENT-DRV-002: pattern is not a
    valid Node RegExp (Invalid regular expression: /…/: Invalid group)"; restored
tree exits 0.
  - **No negative control for the Node transport (MEDIUM).** Four tests mock
    `subprocess.run` to prove the OSError (node absent), non-zero exit,
    unreadable output and wrong-shape branches each produce a gate error.
  - **Negative samples were dead code and coverage was thin (MEDIUM).** The
    negative test now iterates the `NEGATIVES` table under both engines, and
    the tables gained the previously unpinned alternatives (`fully supported`,
    `driver-verified` both hyphen and space forms, `verified support`,
    `hardware verified`, `production ready on`, the installer binary name) plus
    boundary negatives (`unverified support`, `dkms status`, `modprobe` of a
    non-NVIDIA module, `apt-get remove`, `pacman -Q`, `insmod foo.bin`).
  - **Parity claim scoped (LOW).** A new test compares Python re and Node
    RegExp over every sample and requires identical vectors; the claim is
    scoped to those ASCII samples, because the engines diverge in principle
    outside that class (`\b`/`\w` are Unicode-aware in Python and ASCII in
    Node). The earlier "zero drift" wording is not repeated.
  - **Gate reports the inert rule end to end (proved).** `run_gate` on a
    temporary tree with an inert rule and a valid registry row returns 1 and
    names the rule.
  - Six `PREVENT-DRV-002` warnings on the fixture phrase list in
    `tests/driver_lane_policy.rs` are annotated with a reason-bearing
    `guardrails-allow` comment; the scan reports zero DRV-002 warnings.
  - This record's own prose no longer quotes the DRV-003 installer-command
    literal (it is described instead), so `regression_check --pre-commit` no
    longer fires PREVENT-DRV-003 against it.
  - `openspec/SHA-PROVENANCE.md`'s row is recomputed `pinned`: last commit
    `03948d93f411fcf42e9c5562b501d9343360560f` (2026-12-26), citing
    `4a0b1b56b0403ec96582bc88dd96582afcee4ea9`,
    `b0ea8a6bf6d6fc1b77a102087db1ad1ab83dcee8` and
    `c8c7bc9d59ddc2d803cfdadebddc32e978d1a1d3`.
  - A failure-registry row records the silent-inline-flag failure class; its
    named regression is the compile test
    (`PatternRuleTests.test_every_enabled_pattern_rule_compiles`) — the
    `run_gate` wiring test is `PatternRuleGateTests.test_run_gate_reports_the_inert_rule`,
    named in the erratum below.
  Suite size after this commit: `python3 -B -m unittest tests.test_prevention`
  reports `Ran 18 tests` `OK`; the gate prints `PASS prevention gate: rows=2`.
  The module is 596 lines, under the 600-line hard limit.
  gitleaks remains `NOT_RUN` (binary absent). No requirement changed.

- 2026-12-26 — post-commit audit of `bd5640b`, 15 findings raised, 13
  confirmed (2 refuted). The tick pass re-adjudicated the three ticked boxes
  and found all three met (it also re-ran the ~2.07M-sample differential over
  every alternative and a real gitleaks 8.30.1 binary confirming the AND
  semantics); no tick was withdrawn. Confirmed findings and corrections:
  - **A wrong-shaped rules file was fail-open (MEDIUM).** `{}`, `{"rules": []}`,
    `{"rules": ""}` or a misspelled top-level key loaded zero rules, passed the
    gate, and left every PREVENT-DRV rule inert — the same class the wiring is
    meant to catch (the bundled scanner baseline carries no PREVENT-DRV rule).
    `rule_regex_errors` now requires a dict carrying a non-empty `rules` list of
    objects and fails closed otherwise; a non-string regex field is reported by
    name instead of raising `TypeError`. Measured: with the overlay replaced by
    `{}` the gate exits 1 with "must carry a non-empty 'rules' list; fail
    closed"; restored tree exits 0.
  - **Boundary and prefix alternatives unpinned (LOW).** The sample tables gain
    `fully supportedness` (rejected only by the trailing boundary) and two
    package-manager lines whose package name carries a prefix before the vendor
    token (reached only through the `\S*` wildcards); the lines live as test
    fixtures in `tests/test_prevention.py` and are described here rather than
    quoted, so this record does not fire its own DRV-003 rule.
  - **Quoted gate message (LOW).** The message quoted above omits Node's
    `Invalid regular expression: /…/: ` prefix; the elision is now marked.
  - **The new failure-registry row is record-wrong (three LOW findings).** Its
    evidence says "21 unittests pass" where the module reported 18, its
    timestamp (08:30Z) postdates the commit that carries it (08:01:35Z), and
    its named regression is the compile test rather than the `run_gate`
    wiring test. The registry is append-only — editing a committed row fails
    `registry_history_errors` — so the row stands as published and the erratum
    is recorded here: the true values are 18 tests, a timestamp at or before
    the commit, and `PatternRuleGateTests.test_run_gate_reports_the_inert_rule`
    as the regression that exercises the gate wiring.
    The line that emits the pinned message carries a reason-bearing
    `guardrails-allow FAIL-DRV-INLINE-FLAG` marker, because the row's own
    regression pattern necessarily matches its emitter.
  - **Provenance bookkeeping (HIGH/LOW).** The manifest summary still read
    15 pinned / 47 recorded after the wave3 row flipped: it now reads 16 / 46
    (recounted from the table). The device-parity row now names its actual last
    commit `c8c7bc9d59ddc2d803cfdadebddc32e978d1a1d3`, and the narrative bullet
    for the wave3 resolution carries the dated flip.
  - **Suite restructure.** The overlay-rule helpers moved to
    `tests/prevention_rules.py` (imported dual-mode: script path and package
    path), so the gate module is 535 lines; the suite reports `Ran 19 tests`
    `OK` and the gate `PASS prevention gate: rows=2 named_tests=2`.

- 2026-12-26 — post-commit audit of `cfeed88`, 5 findings raised, 4 confirmed
  (1 refuted). Corrections landed here:
  - **Rules with no regex field were still fail-open (MEDIUM).** The shape
    check covered the top level only; an overlay whose rules were metadata
    (`{}`, a misspelled `regex` field, both fields null) loaded zero compiled
    patterns and passed. An enabled rule must now carry a non-empty string
    `pattern` or `forbidden_context`, and an overlay that yields zero compilable
    enabled rules fails closed.
  - **A severitiless or unknown-severity rule was inert (LOW).** The scanner
    loads only `critical`/`error`/`warning`; an enabled rule outside that set
    now fails closed by name instead of compiling into a rule the scanner
    drops.
  - **The sibling import broke a by-path caller (MEDIUM).** The dual-mode
    fallback used an absolute import that needs `tests/` on `sys.path`;
    `tests/test_prevention_gate.py` loads the gate by path under a synthetic
    top-level name, so `python3 -B -m unittest tests.test_prevention_gate`
    failed. The fallback now loads the sibling with
    `importlib.util.spec_from_file_location`, so no caller's `sys.path`
    matters. All four invocation modes pass: the suite, the gate script, the
    by-path suite and the by-path script.
  - **Two durable record lines restated the corrected wording (LOW).** The
    bd5640b record and the traceability row now name the compile test as the
    row's regression and point at the erratum for the gate-wiring regression.
  Suite size: `Ran 19 tests` `OK`, gate `PASS prevention gate: rows=2
  named_tests=2`; the gate module is 547 lines.

- 2026-12-26 — post-commit audit of `395628e` + post-release audit of
  v0.1.0-alpha.12 (`2b1f972`), 5 findings raised, 3 confirmed (neither of two
  refuters dissented), 2 refuted (both refuters each). Corrections landed
  here:
  - **An enabled rule carrying only `forbidden_context` passed while the
    scanner compiles it as match-everything (HIGH).** The gate required a
    non-empty string `pattern` or `forbidden_context`, but the scanner compiles
    `rule.pattern` unconditionally — a missing pattern becomes Node's
    match-everything group — so a context-only rule would flag every scanned
    line the suppression does not cover, while the gate certified it. Every
    enabled rule must now carry a non-empty string `pattern`, and the named
    error states the scanner contract.
  - **A present-but-non-string `pattern`/`forbidden_context` was silently
    dropped (MEDIUM).** The field filter kept only non-empty strings and
    discarded any other present value without an error, while the scanner
    coerces a truthy value into a different regex and skips a falsy
    `forbidden_context` entirely (dropping its suppression). A `pattern` that
    is null or mistyped is now named separately from a missing one, and
    `forbidden_context` — optional; an explicit JSON null is the one accepted
    no-context form (the scanner's truthy guard skips it and every other
    falsy value too), while `''`, `false` and `0` fail closed rather than
    being coerced or silently treated as absent; any other present value must
    be a non-blank string (a whitespace-only suppression would void nearly
    every hit).
    Measured after the fix: the three shapes the audit proved pass-fail-open
    (`{"pattern":"foo","forbidden_context":7}`, the context-only rule,
    `{"pattern":null,"forbidden_context":"safe"}`) each fail closed by name;
    `python3 -B -m unittest tests.test_prevention` reports `Ran 20 tests`
    `OK`; the gate prints `PASS prevention gate: rows=2 named_tests=2`; all
    four invocation modes (suite, gate script, by-path suite, by-path script)
    pass.
  - **The alpha.12 release note miscounts the inert rules (MEDIUM).** Its
    sentence reads "so three rules were silently inert"; only two rule_ids
    carried the inline flag — `PREVENT-DRV-002` and `PREVENT-DRV-003` — across
    the three rewritten strings the note names correctly in the next clause.
    The note is a tagged block and is never rewritten (same disposition as the
    alpha.11 tally): this record is the correction, the next release note
    carries the corrected wording, and the `FAIL-DRV-INLINE-FLAG` registry
    row's matching "all three rules were inert" phrasing joins that row's
    errata list (the registry is append-only, so the row stands as published —
    true values already listed above: 18 tests at that commit, a timestamp at
    or before it, `PatternRuleGateTests.test_run_gate_reports_the_inert_rule`
    as the gate-wiring regression, and two — not three — inert rules).
  Two findings were raised and refuted during verification (both refuters
  each) and are not acted on: the window holds `git rev-list --count
  v0.1.0-alpha.11..v0.1.0-alpha.12` = 6 commits because the demoting release
  commit is counted — the five-change cadence and `check-release`'s
  count=0-at-release behavior are specified; and `2b1f972` writes four blank
  lines before the demoted `## v0.1.0-alpha.11` heading where older demotions
  use two — README spacing no gate reads (`check-release` PASS at the tagged
  head). No task row changed state; the records dimension re-verified the
  ticked rows' claims and raised nothing. No requirement changed; no tagged
  block rewritten. gitleaks remains `NOT_RUN` (binary absent).

- 2026-12-26 — post-commit audit of `11200f8` + `1284782`, 10 findings
  raised, 8 confirmed, 2 refuted (both refuters each). Corrections landed
  here:
  - **`re.compile` surprises escaped as tracebacks (LOW).** The compile loop
    caught only `re.error`/`TypeError`, so `OverflowError` (huge repetition
    counts) and `RecursionError` (deeply nested groups) left the gate as a
    crash instead of a named error. Both are now caught and named, and the
    wrapper catches them as fail-closed lines too.
  - **A whitespace-only `pattern` was rejected while the scanner runs it
    (LOW).** Only the empty string becomes the match-everything group; `" "`
    compiles to a real regex in both engines. The emptiness test is now
    `== ""`, and a whitespace-only `forbidden_context` is still rejected
    because that suppression would void nearly every hit.
  - **The zero-compiled guard rejected the scanner's supported off shape
    (LOW; one of two refuters dissented).** A disable-only overlay (every
    entry `enabled: false`) is the supported off shape for a bundled rule —
    the same-id merge replacement plus the scanner's `enabled !== false`
    filter — so the guard fired on a supported shape, not on an inert rule.
    With the per-rule checks in place it had no other reachable case; it is
    removed, and a disable-only overlay is pinned as a passing test.
  - **The previous record overstated the `forbidden_context` contract and the
    falsy-value clause (two LOWs).** Explicit JSON null is accepted (the
    truthy guard skips it) and a falsy `pattern` is coerced, not dropped; the
    bullet is reworded accordingly.
  - **Three documentation corrections landed in the correction commit
    outside this file.** The 53→62 two-step count-note rewrite in
    `openspec/changes/alternate-driver-support/tasks.md` — reconciling the
    three inline rewrites there and the `sprint-plan.md` route row and
    `sprints/01-research-and-wiring.md` gate list that the audited commit
    `1284782` had landed with a single-step note — the scenario-location
    attribution added to that same dated note, and the
    `openspec/changes/evidence-governance-addenda/tasks.md` scope note
    (added in `1284782`) moved to the file end so the 2026-12-25 audit's
    subsections stay contiguous. The eight confirmed findings are these
    three plus the five itemised above.
  Two findings were refuted: the `forbidden_context` falsy-value rejection
  (deliberate strictness, not a suppression-void — JSON null is the one
  accepted no-context form and `''`/`false`/`0` fail closed; the
  suppression-void rationale names only the whitespace-only shape, which
  stays rejected) and the scope note's 8-of-45 figure at the release SHA (it
  matches the 5.1 record). Measured after the fix: suite green, gate line
  unchanged, the coercion and overflow shapes fail closed by name. No task
  row changed state; no requirement changed.

- 2026-12-26 — post-commit audit of `ec4baff`, 5 findings raised, 5
  confirmed (four unrefuted by either refuter; one with one of two refuters
  dissenting), none refuted by both. All five are record-level; no code
  defect and no requirement change. The audit re-measured and upheld the
  underlying counts: 53 packages at the release SHA (8 pinned / 45
  recorded-no-citations), the five delta-bearing packages and the 58/4
  pre-fix intermediate at `11200f8`, 62/62 at `ec4baff`, and the gate's
  measured shapes (explicit null accepted; `''`, `' '`, `false` and `0`
  rejected). Corrections landed here and in
  `openspec/changes/alternate-driver-support/tasks.md`:
  - The previous record's "8 confirmed" itemised only five; the three
    documentation corrections it landed outside this file are now named in
    the added bullet above.
  - The `forbidden_context` contract sentence said "non-empty string" where
    the gate requires non-blank, and called the explicit-null acceptance a
    match for "the scanner's truthy guard" although that guard skips every
    falsy value; the sentence now names null as the one accepted no-context
    form and `''`/`false`/`0` as fail-closed.
  - The refuted falsy-value finding's rationale conflated falsy values with
    the whitespace-only suppression-void shape; it is reworded to deliberate
    strictness with the whitespace-only shape named separately.
  - "Documented off-switch" was an uncited adjective — no DevGate document
    names the disable-only overlay as the off switch; it is now the
    supported off shape backed by the `enabled !== false` filter and same-id
    merge replacement, and the matching comment in
    `tests/test_prevention.py` is aligned.
  - The dated note in `alternate-driver-support/tasks.md` cited "its
    design.md records exactly that" for the scenario location; the location
    is recorded in the package's `proposal.md` and `traceability.md`
    (design.md's own wording untouched).
  No task row changed state; no tagged block rewritten; the
  `FAIL-DRV-INLINE-FLAG` registry row's errata list is unchanged. gitleaks
  remains `NOT_RUN` (binary absent).

- 2026-12-26 — post-commit audit of `6c897f7`, 2 findings raised, 2
  confirmed (both unrefuted by either refuter), none refuted. Both describe
  one attribution defect in the itemisation bullet added by that commit: it
  said the three documentation corrections "landed in the same commit"
  while the history splits them — the three inline rewrites at
  `openspec/changes/alternate-driver-support/tasks.md:71,76-78,104` and the
  `sprint-plan.md:16` route row and `sprints/01-research-and-wiring.md:49`
  gate line landed in the audited commit `1284782` (with a single-step
  count note), while the correction commit `ec4baff` landed the two-step
  note rewrite, the scenario-location attribution and the scope-note move
  (the note itself added in `1284782`, only moved in `ec4baff`). The bullet
  is reworded to split the attribution by commit. The audit's integrity
  dimension upheld `6c897f7` otherwise: three files changed, no checkbox
  changed state, no tagged block rewritten, no registry row edited, the
  `tests/test_prevention.py` change comment-only, suite 20 tests and the
  gate line unchanged; its cross-reference dimension upheld the
  proposal.md/traceability.md citation and the `enabled !== false` + same-id
  merge backing. No task row changed state; no requirement changed.
  gitleaks remains `NOT_RUN` (binary absent).

- 2026-12-26 — combined post-commit audit of `a06f93b` (the `6c897f7`
  corrections) and `19cf6f7` (Release v0.1.0-alpha.13), 2 findings raised,
  2 confirmed (neither refuter refuted), none refuted. Both describe one
  defect: the alpha.13 note in `README.md` carries the owed correction to
  alpha.12's "three rules were silently inert" — the count is corrected to
  two rule_ids across three rewritten strings — but says "the tagged
  alpha.12 note above", while the newest-first layout puts alpha.12 below
  (the v0.1.0-alpha.7 note at `README.md:110` uses "below" correctly). The note block is tagged and is
  never rewritten post-tag: recorded here as erratum, and the
  v0.1.0-alpha.14 note carries the corrected "below" wording. The integrity
  dimension upheld both commits: README-only release commit, tag
  `v0.1.0-alpha.13` light and at `19cf6f7` (never moved), `check-release`
  PASS count=0 latest=v0.1.0-alpha.13 at HEAD, no task row ticked, no
  registry row edited, and the itemisation bullet `a06f93b` added splits
  the attribution by commit exactly as `git show` hunk positions show. No
  GitHub Release object was created for alpha.13 and none is authorized.
  gitleaks remains `NOT_RUN` (binary absent).

- 2026-12-26 — cell note for the cargo-gate work in the same window: the
  interposer recorder race and the clippy sentinel fix are recorded as
  `FAIL-SONAME-TEST-RACE` (fix `fc5c09d`), the tree-wide rustfmt close-out
  as `0de3b73`, and the measured cell in
  `docs/qa/2026-12-26-g0-cargo-cell.md`. The alpha.13 note's "above"
  erratum above rides alpha.14's note per the tagged-block rule.

- 2026-12-26 — combined post-commit audit of `05c7cb9` (the `2b4b855`
  corrections) and `1958e38` (the process-failure registry rows), run in the
  single-auditor shape that replaced the retired finder/refuter fleet. Two
  findings raised, both process-level rather than content defects: the
  generated-timestamp-only drift in `.guardrails/openspec-proof-ledger.json`
  (semantic rebuild identical to HEAD; verified and restored) and the
  repository-wide cadence failure `count=27` (corrected by the alpha.14
  recovery tag, recorded as PROC-07 in the failure registry). Everything
  scoped was upheld at HEAD `1958e38`: checksums 77/77, spec-index,
  version-truth, traceability (29/62 covered, 33 dispositioned, 0 unhandled),
  `openspec validate --all --strict` 63/63, 34 release tests and the other
  five stdlib modules, regression check over `2b4b855..1958e38` clean, a
  D-REV-1 sweep of all 70 added lines with zero matches, and the proof gate
  at 29/62 with the honest-red 34-failure check baseline unfixed as required.
  The findings-ledger change is strictly append-only (15 added / 0 deleted
  lines, PROC-01..PROC-06 at `findings-ledger.md:363-376`). All six claimed
  `05c7cb9` fixes adjudicated SUPPORTED against the code — the D-4/D-8
  split, the four-layer readiness guard (independently re-verified with an
  in-memory 63-case run: 19 clean values pass, 44 placeholders refused), the
  three measured run classes, the task-2.4 registry citation, the errata and
  the gate-summary claims. Ticks applied: none — no commit in the pair made
  any task row genuinely complete, and no NOT_RUN or hardware-pending
  evidence was promoted. No task files were edited by the audit.

- 2026-12-26 — follow-up single-auditor pass over `7227c40` (Release
  v0.1.0-alpha.14), `c64272e` (the nvdriver re-verification record) and
  `8fcd5f6` (the audit/registry records). Verdict PASS WITH FINDINGS,
  process-only: exactly one `## Latest alpha:` heading remains, the demoted
  alpha.13 body is byte-identical to its tagged text, the release-note
  spot-checks all trace to the named commits, the lightweight tag resolves
  directly to `7227c40`, the tagged postcheck PASSes with the labelled
  window-count-28 recovery warning and the following HEAD correctly counts
  `count=2`. The public hardware claims in `c64272e` trace line-by-line to
  the three `check-cuda` logs (byte-identical outputs, 14 zero deltas and
  five EOS-terminated generations each) and the gitignored measured record;
  the both-addenda check is strictly append-only (25 + 24 added lines, 0
  deleted); no refuter verdicts were invented; D-REV-1 passed on all 165
  added lines. The sole finding is the audit-generated proof-ledger
  timestamp drift, restored by the lead. Ticks applied: none — dev-cell
  hardware evidence does not deliver the unprovisioned CI lane, and no row
  otherwise newly satisfied its evidence requirement.

- 2026-12-26 — third single-auditor pass, over `e86a8e5` (the 1.101.0 gate
  measurement), `9004f13` (second-pass records) and `4270ea8` (Release
  v0.1.0-alpha.15). Verdict PASS WITH FINDINGS. Every QA-note number in
  `e86a8e5` was independently re-derived from the raw logs (44/0/0 default
  across 41 suites, 77/0/2 cuda, 32 passed/1 ignored chat-api lib,
  174/0/108 all-features, both clippy forms and the strict no-exception
  form at zero warnings, fmt empty-log clean, release build green, NVRTC
  13.1 both-pass and 12.4 pin-pass with the documented discovery host
  conditionality); no live "unmeasured 1.101.0" clause survives and all 40
  task-box states are unchanged. `9004f13` is strictly append-only
  (16 + 18 added lines, 0 deleted) and its PROC-03 disposition citations
  hold. alpha.15: one Latest-alpha heading, alpha.14 demoted with a
  byte-identical body, lightweight tag resolving directly to `4270ea8`,
  postcheck `PASS count=0 latest=v0.1.0-alpha.15`. Ticks: none. D-REV-1:
  clean over all 144 added lines.
- 2026-12-26 — **erratum for the tagged v0.1.0-alpha.15 note** (the tagged
  block is never rewritten): its Verify line predicts `WARNING release
  v0.1.0-alpha.15 recovered an overrun: window count=5 reached limit=5`,
  which the gate does not emit. Mechanism, independently confirmed by the
  audit: `recovered()` labels recovery only when `release.count > limit`
  (`scripts/check-release.py:273-275`), while candidate refusal tests
  `count >= limit` (`:341-343`) — a window of exactly 5 therefore refuses
  candidate mode pre-tag (`count=5 … recover with v0.1.0-alpha.15 now,
  without rewriting history`, verified by re-evaluating the gate's
  functions) yet earns no recovery label post-tag. The correct expectation
  is `python3 -B scripts/check-release.py` printing `PASS count=0
  latest=v0.1.0-alpha.15` with **no** alpha.15 recovered-overrun WARNING.
  Re-running candidate mode after the tag exists correctly reports the
  out-of-sequence/next-alpha.16 error instead, so the Verify line's
  candidate-refusal sentence is a historical record of the pre-tag run.
  Correction to carry into the v0.1.0-alpha.16 note: when the window count
  equals the limit exactly, expect PASS count=0 with no recovered WARNING.

- 2026-12-26 — P0.1a post-commit audit, session `rustilio-auditor`, pinned at
  `1aac5bed7c49c221c7d9e123870ca863bf2b722b`. Verdict: **FAIL for task
  acceptance; the corrected document content passes**. This reviewer did not
  accept P0.1b. Measured `git rev-parse 188dfde` =
  `188dfdea0f5a984d3d601fccac968eb017c4ef3e`; `git diff --name-only
  188dfde..582794f` lists exactly nine snapshot paths and `--shortstat` totals
  `9 files changed, 809 insertions(+)` with zero deletions. All four reference
  rows and all nine snapshot rows were read against their cited sources;
  supersession, drift labels and non-baseline separation hold, and the writer
  left every task box unticked. The exact D-REV-1 sweep over all 115 added
  lines found zero private paths, host/account tokens, serial/key or PCI/MAC
  patterns. `NOT_RUN` occurs only as a gate disposition, never an evidence
  class.
  Two source-provenance statements were false: the llama.cpp functional sources
  are linked on moving `master`, and Ollama's are on `main` plus the live docs
  site (`docs/review-2026/engine-comparison.md:33-34,297-301`), not at their
  release tags as `baseline-ledger.md:55-56` claimed. This audit corrected both
  retrieval labels; `75e8274f7e14885d6dbd178e3e92b8e5c70a8804` carries those
  corrections. Release tags and dates remain distinct from unpinned functional
  documentation; no external fetch was performed.
  Offline gates (evidence `measured` from the terminal): checksums 77/77 PASS;
  spec-index regenerated and then PASS; version truth PASS; regression check
  over `1aac5be^..1aac5be` 0 over hard limit, 0 scope gaps, 115 added prose
  lines dispositioned; OpenSpec strict validation 63/63; product-plan 30/30 and
  release 34/34 stdlib tests PASS; proof rebuild 29/62 and proof check exactly
  34 failures (33 unproven plus the known missing acceptance claim), preserving
  the honest-red baseline with no new failure. The rebuild changed only
  `generated`; that timestamp was restored and the file is byte-identical to
  its committed value. A pristine-clone release run at the later captured head
  `bd983aa170100831eab208f59597e03005a8b4f1` printed `PASS count=4 limit=5`;
  it is supplementary current-history evidence, not a claimed run at the pinned
  audit head. Runs that used the wrong cwd were discarded rather than counted.
  Remaining blocker: `scripts/check-product-plan.py:220-224` emits
  `TASK_CHECKED` for **any** `[x]` while this package is proposed. Its pre-tick
  run is 0 errors, so ticking 1.1–1.2 would create a new red result. This
  prose-only audit cannot change that validator and does not waive it:
  **no ticks were applied**. `traceability.md` therefore records content
  verification, not completed task acceptance. P0.1b's required P0.1a
  acceptance precondition is **not supplied by this audit: stop acceptance**.
  Later commits landed during the review and asserted acceptance before this
  record existed; they require their own audit and reconciliation. The mechanical
  INDEX update names later artifacts without certifying them; their content,
  README release prose and task state were not adjudicated here. During closure,
  uncommitted replacements to the task validator also appeared. The last
  measured intermediate had a checksum mismatch and `test_product_plan.py`
  reported 32 tests with one failure; this audit did not use that unreviewed
  replacement or waive either red result. It requires separate post-commit
  review before it can change the acceptance disposition.
