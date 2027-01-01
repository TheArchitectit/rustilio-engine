# PT-0050 device evidence review - 2027-01-01

Reviewer role: independent audit (`rustilio-auditor`). I did not write this work.
Audited tree: `4d813c0e10c1474da18ecc90865408de1fbb0c8e` on
`work/2027-01-01-pt-0050-74308ef5ed15`, in the claim checkout.
Nothing here executed a test, a build, a cargo or rustc command, or touched a
device. The recorded runs are the evidence; the readings below are re-reads of
this tree at that SHA.

Verdict: **REFUSE at `4d813c0e`, fail-closed, on one missing leg and two record
defects that are correctable without a code change.** The GPU leg is verified in
substance and is not what fails.

## What I read, and how

```sh
git log -1 --format='%H %s'                      # 4d813c0e, clean tree
git ls-remote origin 'refs/heads/work/2027-01-01-pt-0050-74308ef5ed15'
git merge-base --is-ancestor <sha> 4d813c0e      # per SHA below
git diff --stat 40ae527f 4d813c0e                # the run-SHA to tip delta
git diff --stat a4e7c811 4d813c0e -- src tests crates scripts
git diff --stat e92cf6f7 4d813c0e -- src tests crates scripts
git branch -a --contains <sha>
git log --oneline --all -- docs/GPU-HOSTS.md
grep -rn "fn <name>" --include='*.rs' .
grep -rn "spec: minicpm5-packed-moe" --include='*.rs' .
```

Branch tip equals the submitted SHA on `origin`. Working tree clean.

## GPU leg: verified

- `tests/minicpm5_device.rs:172` is
  `real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device`, the
  exact name in the record. Feature-gated `cuda` (line 169) and
  `#[ignore = "live-lane LQ-026 requires the pinned 9.1 GB MiniCPM5 pack, ..."]`
  (line 171), so it is device-only, as the record states.
- `crates/rustilio-cuda/src/cuda/tests.rs:69` is
  `the_real_backend_declares_the_device_kind`. It opens `Cuda::new(0)` and
  asserts `kind() == BackendKind::Device` and `kind() != BackendKind::Host`
  (lines 70-74), which is the assertion the record describes, including the
  refusal of the trait default. The documented invocation on line 66 is the one
  the record quotes.
- `crates/rustilio-cuda/src/cuda.rs:765-766` returns `BackendKind::Device`, so
  the fix the record describes is in the tree.
- `src/minicpm5_device.rs:199`
  `the_operator_row_splits_the_steps_by_where_they_ran` asserts both printed
  shapes the record quotes: `path=packed projection=device q4k_weights=device
  q6k_weights=device activation_quant=host` and the host form
  (lines 200-224). `Operators::of` reads `backend.kind().label()` (line 99),
  so the row is the backend's answer and not a restated one.
- `tests/graph_state.rs:324` and `:404` are the two matching tests named in the
  record; `tests/live_lane_policy.rs:266` is the manifest join it names.
- Run SHA `40ae527fcbe21f3e787ca800c9160b05568f4748` **is an ancestor of the
  audited SHA**, and `git diff --stat 40ae527f 4d813c0e` reports exactly one
  changed file, +84 lines, the evidence record itself. The code the device run
  exercised is therefore byte-identical to the code at the audited SHA. That is
  the check I could make and it passes.
- The record keeps its limits: the served-request row and the SSD attribution
  row are explicitly not claimed, no P5 row, no qualification, no fit, memory,
  speed or support claim, and the shared-workstation numbers in
  `pt0050-device-kind.md` are labelled as feeding no qualification. I found no
  overclaim on that axis.

## Findings

### F-1 (blocking) The check-path leg is not recorded at the accepted code

The record's `Tests executed:` section names `a4e7c811`, and
`pt0050-device-kind.md` says the device numbers were measured at `e92cf6f7`,
"which this tree contains unchanged".

- `git merge-base --is-ancestor a4e7c811 4d813c0e` fails; same for `e92cf6f7`.
  `git branch -a --contains` puts both on `work/2027-01-01-pt-0050-896828a6e96f`
  only, an earlier claim line that this history does not contain.
- Those trees are not the audited code: `git diff --stat` from either SHA to the
  tip reports 19-20 changed files, +933/-282 and +948/-284, including 57 changed
  lines of `tests/minicpm5_device.rs`.

So the sentence "which this tree contains unchanged" is false at the accepted
tree, and the only cargo/clippy/build results on record describe different code.
The owner's rule needs named tests that were executed and pass at the exact
commit on the check path and on a GPU; the GPU leg is satisfied and the
check-path leg is not. A missing leg leaves the partition unaccepted.

Corrective path, both acceptable: re-run the check-path suite at the code
identity `40ae527f` (equal to the tip, proven above) and record it in the
accepted tree, or record the same at the tip with a fresh build; and either way
replace the stale "contains unchanged" wording with the SHA and the proof.

### F-2 (blocking) The cell record names the wrong SHA as the submitted one

`pt0050-device-cell-2027-01-01.md:6` calls
`40ae527fcbe21f3e787ca800c9160b05568f4748` "the exact submitted revision". The
submission is `4d813c0e`, one records-only commit later. The record must name the
accepted SHA and state the delta, since the accepted record has to carry the SHA
its GPU evidence attaches to.

### F-3 (high) The cited GPU-host policy does not exist in the accepted tree

`pt0050-device-cell-2027-01-01.md:4` cites `docs/GPU-HOSTS.md` for the
`[gpu-host-a]` label and the identity rule. `docs/GPU-HOSTS.md` is absent at the
audited SHA and absent from `origin/main`; `git log --oneline --all --
docs/GPU-HOSTS.md` shows it only in `9b41c21d`, on the unmerged branch
`work/2027-01-01-ci-gate-debt-batch1`. The link is dead and the placeholder is
defined nowhere in the accepted tree, so the record's host statement is not
resolvable from the tree it is accepted into.

### F-4 (medium) Two live-lane manifest rows still describe the superseded state

`tests/live-lane.json` at the audited SHA keeps `LQ-026`'s blocker as "the runs
recorded so far are on a display-active shared workstation and feed no P5
qualification" (line 393) and pins `LQ-027` to cell `cuda-device-q35` with a
blocker saying the kind "is readable only from a real cell" (lines 380-391). The
new record reports an approved-cell run of both rows on the MiniCPM5 lane. The
manifest and the evidence now disagree; neither edit is a code change.

### F-5 (low) No tree test carries the requirement's spec marker

`grep -rn "spec: minicpm5-packed-moe" --include='*.rs'` returns markers for 02,
03, 16 and 17 only. `minicpm5-packed-moe-05` is joined to its tests by the
record's prose, not by the in-tree marker the repository uses elsewhere, and the
spec table row still reads `NOT_RUN`. The served-row leg is openly unclaimed
(honest), so `-05` cannot be closed by this acceptance.

## Observation, not a finding

O-1. The decoded-path per-case largest values and the three worst keys in the
cell record are digit-identical to the shared-workstation record
(`7.8421736e-1`, `1.4543533e-5`, `4.0978193e-8`, `2.3245811e-6`) while the
packed path moved in the seventh to ninth digit (`6.604066219139314e-3` against
the earlier `6.604065977370501e-3`). That is consistent with a deterministic
decoded reduction and does not by itself indicate anything wrong, but the raw
logs are said to be off-tree, so I cannot confirm the decoded rows were reprinted
by this run rather than carried over. The holder should confirm it before the
reprinted rows are cited.

## Identity check

No hostname, username, home path, serial, PCI address, private IP or topology
appears in the four submitted records. The card model and driver version named
in the cell record are the class the owner's policy itself records, and the only
identity label used is `[gpu-host-a]`. Passed, subject to F-3 making that label
resolvable in the accepted tree.

## Routed

- `minicpm5-packed-moe-05`: partial, and correctly reported as partial. Not
  closable here; the served-row leg keeps its own owner and run.
- LQ-026 and LQ-027: GPU tests verified present and exercised at the code
  identity of the accepted SHA. Their manifest rows need the F-4 correction.
- No nvdriver or alternate-driver claim is made or reviewed here, so the source
  gate is not engaged by this record.

## Verdict

REFUSE at `4d813c0e`. Accept at the re-anchored tip that carries this record once
F-1 and F-2 are written into the tree and F-3 is resolved or the citation is
withdrawn; F-4 and F-5 are corrections to carry in the same commit or an
immediately named follow-up with an owner.
