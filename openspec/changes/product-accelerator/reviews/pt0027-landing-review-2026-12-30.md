# Landing review — PT-0027 batched-prefill device-kernel follow-up (window 61)

- **Reviewer:** independent session; no writer context, no part in the work.
- **Reviewed revision:** `f37d3ff200fa65c073d8d6481c63b0e5abce4d37` on
  `work/2026-12-30-pt-0027-e4aebc47d920`, tagged `v0.1.0-alpha.61`.
- **Base:** `391d8b9694e91c0714e122f722b7d91afe5421e9` on `main` (the merge-base
  equals the base and the branch is linear: four commits over `main`).
- **Verdict:** REVIEW PASS. No blocking finding; seven non-blocking notes, none of
  them a code defect this tip introduces.
- **Label convention:** *inspected* = read from disk; *measured* = a command was
  run at the revision named; *inferred* = conclusion from two measured facts;
  *unverified* = not reproducible here, with its blocker.

## 1. Scope and provenance

`git diff --name-status 391d8b9..f37d3ff` (*measured*):

```text
M  README.md
M  openspec/slices/requirement-map.md
M  src/packed_operators.rs
M  tests/prefill_scaling.rs
M  tests/test_slices_tracker.py
```

Five files, three code/registry edits and the release record. Nothing else from
the batched-resident line rode along.

The two cherry-picks are byte-identical to their originals on
`preserve/pt0026-batched-resident-tip` — `git show <commit> | git patch-id
--stable` (*measured*):

```text
ca2156c b0e962c84c0b0284544f023d95a6e3c18d19c3ca  Read file-backed Q6_K projections up to MAX_ROW_ELEMENTS per tile
8a18621 b0e962c84c0b0284544f023d95a6e3c18d19c3ca  Read file-backed Q6_K projections up to MAX_ROW_ELEMENTS per tile
155aa87 d99817e7eebd4d46f2705e6b35bedeb45468ff42  Allow the scaling harness to select prompt lengths
27ca7bc d99817e7eebd4d46f2705e6b35bedeb45468ff42  Allow the scaling harness to select prompt lengths
```

Identical patch ids in both pairs, one file each. The source line's later commits
— the batch/tail device unit tests, the parity bisect and the recorded device
prefill failure at one token (`03fc34a14fd17a1c377bb0df0ca8653f6c11c5b4`, `b0a3403aee31f3af9ec3f4f473070657c57604f0`, `b2024ec9e66745b1158e5410fb247490bc4f1b6d`, `5a7387b5864b3f6d6e5c669bbe16040cdc0062f5`) — are
**not** on this branch (*measured*: the five-file diff above).

### `ca2156ca6e13c27e4b317d18d284b484f3917a51` — full-tile read keeps the per-row path (inspected)

`src/packed_operators.rs` computes one predicate and one step, then branches:

```rust
let packed_q6k = self.q8_activations
    && span.kind() == crate::gguf::Kind::Q6K
    && backend.supports_q6k_q8k();
let step = if packed_q6k {
    (crate::gguf::MAX_ROW_ELEMENTS / self.cols.max(1)).max(1)
} else {
    TILE_ROWS
};
```

and inside the loop the non-packed arm is unchanged —
`span.read_rows(file, …)` then `decoded.matvec(*backend, x)` (`apply`) or
`decoded.matvec_batch(*backend, xs)` (`apply_batch`), still stepped by
`TILE_ROWS = 128`. The per-row CPU decode path is therefore intact as the parity
reference the requirement names. The step formula divides the same limit the
reader enforces itself (`read_packed_q6k_rows` refuses `elems > MAX_ROW_ELEMENTS`,
`src/gguf.rs:22,149-152`), so a full tile can never exceed the reader's bound; for
the served widths it is 204 rows at 5120 columns and 95 rows at 11008, both whole
multiples of 256 columns. The CUDA batch launch sizes its grid by `rows`
(`grid_dim: (rows.div_ceil(BLOCK_ROWS), chunks, batch)`, `src/cuda.rs:576-580`)
and its partial buffer by a checked `rows * chunks * inputs.len()`, so the wider
tile needs no kernel change and there is no fixed row cap to overrun. No tolerance,
no `#[ignore]`, no gate and no call was removed.

### `155aa8788f816223c91bc0d056ad2092d97ff3a4` — the harness selector only (inspected)

`tests/prefill_scaling.rs` gains `lengths()`, which reads
`RUSTILIO_PREFILL_LENGTHS` and falls back to `DEFAULT_LENGTHS = [512, 1024, 2048]`;
`LENGTHS` is renamed, `prompt_of`, the two paths, `CONTEXT` and the assertions are
untouched, and the test keeps
`#[ignore = "requires RUSTILIO_Q35_MODEL and RUSTILIO_PREFILL_SCALING=1; the lead runs measured timing"]`.
It selects which lengths run, nothing else.

## 2. Registration correctness

The rows satisfy the first-registration validators (*measured*, real tracked
files):

- **One canonical owner.** `product-accelerator:product-accelerator-19` appears in
  exactly one partition, `PT-0027`; no other partition lists it.
- **No duplicate requirement row.** `openspec/slices/requirement-map.md` carries 19
  distinct `product-accelerator-*` rows, ids unique, `-19` once.
- **No unknown task ref.** All three of `TK-0129..TK-0131` exist in
  `task-map.jsonl` and in `tasks.md` §5 (`5.1`/`5.2`/`5.3`), and every task ref of
  every `requirement-tasks.jsonl` row resolves.
- **No dependency cycle.** `registry.jsonl` `SL-0026` (alias `P5.2c`) depends on
  `SL-0025` with a named `dep_notes` entry; no slice depends on `SL-0026`;
  `PT-0027` declares `depends_on: ["PT-0026"]` and no `blocked_on`.
- **Map, registry and floor agree.** Requirement map `-19 → SL-0026`, registry
  `SL-0026 → product-accelerator`, floor `product-accelerator 19`, sum `82`:
  consistent. The floor moved 18→19 and 81→82, a tightening, not a relaxation.
- **The requirement has ≥2 scenarios.** `spec.md` "Batched-prefill device kernels"
  has three, and its closure row is `NOT_RUN` in all three columns, which matches
  what the tip lands.

`python3 -m pytest tests/test_slices_tracker.py tests/test_gate_wiring.py -q`
(*measured*):

```text
13 passed, 103 subtests passed in 0.14s
```

`python3 -B scripts/check-openspec-sync.py --repo .` (*measured*):

```text
gate-report: openspec-sync OK — 22 checked; sets, claims, route and traceability maps (subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790)
```

`python3 -B scripts/collaboration.py check` (*measured*):

```json
{"message": "gate-report: claim-ledger OK — 26 parents; 27 partitions; 0 finding(s); tip f035db2b8e3d", "ok": true}
```

## 3. Gates at the tip

`CARGO_TARGET_DIR=<review-target-dir> cargo test --locked --all-features`
(*measured*, exit 0):

```text
92 suites, every "test result" line ok
passed 564, failed 0, ignored 134
```

The selected suite stays inert on the default path:

```text
running 1 test
test prefill_first_token_scaling ... ignored, requires RUSTILIO_Q35_MODEL and RUSTILIO_PREFILL_SCALING=1; the lead runs measured timing
test result: ok. 0 passed; 0 failed; 1 ignored
```

`CARGO_TARGET_DIR=<review-target-dir> cargo clippy --locked --all-targets --all-features -- -D warnings`
(*measured*, exit 0, zero `warning:`/`error:` lines):

```text
    Checking rustilio-engine v0.1.0 (<session-checkout>)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 16.73s
```

`python3 -B scripts/check-release.py` (*measured*, exit 0):

```text
PASS count=0 limit=5 remaining=5 latest=v0.1.0-alpha.61 head=f37d3ff200fa65c073d8d6481c63b0e5abce4d37 next=v0.1.0-alpha.62
```

`python3 -B scripts/check-product-plan.py openspec/changes/product-accelerator`
(*measured*): `17 error(s), 0 warning(s)` at the tip and, on a worktree of the
base `391d8b9694e91c0714e122f722b7d91afe5421e9`, the byte-identical error list (`diff` reports no difference) —
see N3. It is not a wired landing gate here.

`python3 -B scripts/topology_hygiene.py --tree` and `--range 391d8b9..f37d3ff`
against the external deny-list (*measured*):

```text
[topology] scope: tree; 1157 input(s); 7 rule(s)
[topology] OK: no deny-list matches
[topology] scope: range; 9 input(s); 7 rule(s)
[topology] OK: no deny-list matches
```

`python3 -B scripts/check-gate-lines.py` (*measured*): `gate-lines: PASS 7 matcher
cases`.

**NOT_RUN, named blocker:** the AIGGP framework gates (`traceability`,
`spec-state`, `spec-index`, `id-inventory`, `proof-gate`, `checksums`,
`completion-audit`, …) live in an untracked `.devgate/` overlay that this review
clone does not carry, so they are `NOT_RUN` here and are not a pass. The writer's
wrapped run is quoted separately by the lead; this review stands on the gates
above. No GPU, driver, device or model command was run.

## 4. Release record truth

`README.md` carries exactly one `## Latest alpha:` block (line 351) and no legacy
`## v0.1.0-alpha.N` section (*measured*: `grep -c` = 1 and 0). `git cat-file -t
v0.1.0-alpha.61` = `commit` (lightweight, exactly the form
`docs/RELEASING.md:63` prescribes), resolving to the reviewed tip; contiguous
after `v0.1.0-alpha.60`.

`git ls-remote github refs/tags/v0.1.0-alpha.6*` (*measured*): the published new
tag is `v0.1.0-alpha.60` only — `v0.1.0-alpha.61` is not yet on the public remote,
so the commit message's "no published tag was moved" is consistent with the
remote, and no published tag can have been rewritten by this cut.

The `Verify:` line quotes `count=0 limit=5 remaining=5 latest=v0.1.0-alpha.61`,
which is a contiguous exact substring of the gate's printable line above (the
line's remaining fields are `head=` and `next=`, omitted from the quote, as the
alpha.60 record also omitted them).

The `Verify:` line's claim that no `recovered an overrun` warning prints for this
window is true and was re-measured: the gate prints twenty WARNING lines, the
newest for `v0.1.0-alpha.60` (`window count=11`), and none for
`v0.1.0-alpha.61`. The mechanism the record names (`release.count > limit`) is
the gate's own condition; the window closed at exactly `count=5`.

`python3 -B scripts/check-release.py --candidate v0.1.0-alpha.62` (*measured*,
exit 1):

```text
FAIL: no substantive change since v0.1.0-alpha.61; a tag-only or README-note-only release is not allowed
```

That is the designed behaviour at a tagged head whose only later commit is the
record itself, and the tag commit `f37d3ff200fa65c073d8d6481c63b0e5abce4d37` is exactly such a README-only commit
(the gate's `substantive()` exclusion), which is why the post-cut count is 0.

The candidate-mode sentence in the `Verify:` line describes the pre-tag state and
cannot be replayed at the tagged commit (`--candidate v0.1.0-alpha.61` now reports
`candidate v0.1.0-alpha.61 is out of sequence; expected v0.1.0-alpha.62`). Its
arithmetic corroborates it: `git rev-list --first-parent --count
v0.1.0-alpha.60..ae984eb` = 5, the window the refusal names, against
`limit=5`. See N5.

## 5. No device, speed or fit claim

The diff adds no benchmark number, no speedup, no support or fit statement. The
`Changed:` line ends with "No device result, model support, speed or fit claim is
made or implied", the requirement-19 closure row is `NOT_RUN` in Implementation
and Verification, and both `product-accelerator-18` and `-19` stay `NOT_RUN`. The
harness keeps its `#[ignore]` reason, so every device test stays ignored on the
default path. Recorded for context, not as a finding: the source line this
cherry-pick came from ended in a measured device prefill parity failure at one
token (`5a7387b5864b3f6d6e5c669bbe16040cdc0062f5`, 1.5% logit divergence before batching); this tip lands the tile
read without the failure record and without any device claim, which is the honest
pairing.

## 6. Privacy sweep

Scanned the tip diff, the range, the tree and all four commit messages against the
external deny-list's seven classes (host, host-ai, host-kiosk, runner,
tailnet-address, lan-address, internal-dns) and against `/home/*`, `/mnt/*/*`,
MAC and serial-shaped literals (*measured*): no match in any of them, no IP
literal at all. The added prose names no host, runner, lane, user or path; its
"shared checkout", "the disk" and "the session record" are unaddressed.

## 7. Findings — none blocking

**N1 — LOW, metadata. `ca2156ca6e13c27e4b317d18d284b484f3917a51` carries `Slice: SL-0025`.** That is the closed
predecessor slice (PT-0026), while the commit serves PT-0027/SL-0026. It is
inherited from the cherry-pick's original and no gate reads the trailer, so it
changes nothing about the tree. Worth fixing by hand in a future cut, not by
rewriting this branch.

**N2 — LOW, harness robustness. `lengths()` drops unparsable entries silently
and does not bound the value.** `512,x` yields `[512]`; a length of 0 or past
`CONTEXT = 4096` is accepted and fails later inside the model. The test is
`#[ignore]`d and measures nothing by default, so this cannot affect a gate.

**N3 — INFO, inherited traceability gap.** `check-product-plan.py` reports
`TRACE_MISSING_REQ  traceability.md: requirement not named: Batched-prefill device
kernels`, part of the standing 17. The list is byte-identical at the base
`391d8b9694e91c0714e122f722b7d91afe5421e9` on `main`, so this tip neither adds nor removes a plan error; the gap
was opened by the scope publication on `main`, and the requirement this partition
executes still has no traceability row.

**N4 — INFO, systemic stale digest.** `requirement-tasks.jsonl` binds
`product-accelerator-18` to `spec_sha256 7b3da41b…` while the file now hashes
`7f740b72…` (the new row `-19` carries the current digest). Appending a
requirement to a shared spec file always invalidates the earlier rows' digests:
40 of the 61 rows are already stale at the base, none of them touched by this
branch. No gate re-derives the field, so this is generator design, not a defect
of the tip.

**N5 — INFO, historical claim.** The `Verify:` line's candidate sentence was
measured pre-tag and is not replayable at the tagged commit (N-section 4). It
would read better with the pre-tag revision named, per the repo's
command-and-revision rule.

**N6 — INFO, environment prose in a public record.** The `Changed:` line also
describes local tag hygiene and disk pressure. Neither is a deny-list class and
both are unaddressed, but they are claims about an environment a clone cannot
re-measure, and the "every dropped target cited in the session record" pointer
names a record outside this tree.

**N7 — INFO, spec marker.** `src/packed_operators.rs:1` still reads
`// spec: product-core-06, product-core-07` and `tests/prefill_scaling.rs:1`
`// spec: product-accelerator-18`. Correct for this tip, because `-19` is
`NOT_RUN` and claims no implementation; the marker should gain `-19` when that
row turns real.

## Verdict

reviewed at `f37d3ff200fa65c073d8d6481c63b0e5abce4d37`

REVIEW PASS — fit to land at f37d3ff200fa65c073d8d6481c63b0e5abce4d37
