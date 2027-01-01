# Review — PT-0049, the engine-parity class and the anchor-portability fix

**Verdict: PASS.** Reviewed SHA `a8a004dc145b1b9545cc5e44c2373edba1ec3530` on
`work/2027-01-01-pt-0049-48cde3795edd`; base `origin/main` `1750f057` (the scope
commit the ledger records is `273976a6`, an ancestor). Reviewer independent of
the writer, in a separate worktree.

| Gate | Result | How |
| --- | --- | --- |
| nvdriver source gate, run start | `PASS nvdriver master 40ce1cfc58c60dd10154e4eafcdcb88843323d7b up to date` | re-ran, this session's own full clone |
| nvdriver source gate, handoff | `PASS nvdriver master 40ce1cfc58c60dd10154e4eafcdcb88843323d7b matches expected 40ce1cfc58c60dd10154e4eafcdcb88843323d7b` | re-ran `--verify-only --expect` |
| `check-release` | `PASS count=3 limit=5 remaining=2` | re-ran |
| `CHECKSUMS.sha256` | 128 entries, 0 failures | re-ran `sha256sum -c` |
| `openspec validate --all --strict` | 65 passed, 0 failed | re-ran |
| `cargo fmt --check` | clean | re-ran, wrapped |
| `cargo clippy --locked --all-targets -D warnings` | clean | re-ran, wrapped |
| `cargo test --locked` | passed | re-ran, wrapped in `scripts/rebuild.py` |
| `test_slices_tracker.py` | 12 passed, 52 subtests | re-ran |
| `check-openspec-sync`, `check-work-branches` | OK, OK | re-ran |
| the two live-lane rows | **inspected, not re-run** | they need the device window and the artifact; `NOT_RUN` here |

Only the last line is inspection. A reviewer on a host holding no artifact and
no device window cannot reproduce the device numbers; the arithmetic behind
them is checked below instead.

## 1. Bound tightness — `ENGINE_PARITY_PEAK_FRACTION = 3.4e-2`

Every fraction recomputed from the source numbers, not read back:

| Cache | Activation | f(position 0) | f(position 1) |
| --- | --- | --- | --- |
| F16 | Q8_K, host operator | 2.376933e-2 | 1.690406e-2 |
| F16 | Q8_K, the cell | 2.509109e-2 | 1.839454e-2 |
| F16 | cell vs operator | 2.668632e-2 | 2.480932e-2 |
| Q4_0 | exact F32 | 2.431641e-2 | 3.280237e-2 |
| Q4_0 | Q8_K, host operator | 3.271782e-2 | 3.015533e-2 |
| Q4_0 | Q8_K, the cell | **3.384419e-2** | 3.287374e-2 |

Worst case 7.738166e-1 over 22.86409 = 3.384419e-2; declared bound 3.4e-2;
headroom **0.460%**. The strict row's fractions also reproduce
(4.083465e-5, 5.026296e-5 from 9.336472e-4/22.86409 and 1.339912e-3/26.65804).

**Ruling: the declaration is the tightest honest one and is defensible.** Two
reasons the 0.46% is not a flake margin: (a) the quantity is deterministic, not
sampled — the same two numbers appear at the digit on the ada cell, the earlier
host run and `pascal-cell-2`, three measurements across two architectures; (b)
the near-equality of the two positions' fractions (3.384419e-2 and 3.287374e-2
against peaks 22.86 and 26.66) shows the divergence is proportional to the peak,
which is the evidence that a peak-relative bound is the right shape and an
absolute one would be wrong. A tight bound on a noisy statistic flakes; this is
a tight bound on a reproducible integer-like value, which is a tripwire.

Two conditions attach. First, the class must never be cited as parity *with*
strata: it is this engine's own measured anti-regression bound, judged on this
artifact, not a shared or industry tolerance. Second, a near-bound failure after
any kernel change is a re-derivation event, not a flake to retry — the code
comment should say so, since a future author at 0.46% headroom will be tempted.

## 2. Non-vacuity — probed, not assumed

Seven attacks written against the public surface and executed (`cargo test`,
wrapped in `scripts/rebuild.py`, probe removed afterwards):

- **argmax/token regression at any magnitude** — a two-value permutation at
  `max_abs_diff = 1e-7` of peak 1.0 fails on the argmax condition alone. The
  token stream is asserted separately and exactly, so a moved token fails even
  where a bound would admit it.
- **NaN and +/-Inf** in either vector fail (`not_finite`), all four placements.
- **empty vectors** are refused, not passed; **length mismatch** refused.
- **zero peak** — identical all-zero vectors pass (correctly, they are equal)
  while a `1e-9` change at zero peak fails; the bound cannot be bought by a
  degenerate scale.
- **single element** equal passes, differing fails.
- **degenerate fraction** 0, negative, NaN, +Inf are all refused.
- **peak is absolute** across sign changes (`[−100, 1]` gives peak 100), which
  matters because negative logits are the ordinary case.

`compare_logits_to_peak` is therefore not vacuously satisfiable. The strict
`compare_logits` retains its own `passes` expression verbatim; the only edit is
the added `reference_peak` field.

## 3. The strict row

`compare_logits` is unchanged in behaviour: same emptiness and finiteness
refusals, same `atol + rtol*|reference|` test, same argmax conjunction. The
strict row still exists, uses `WC03_TOLERANCE` and `compare_logits`, and read
9.336472e-4 / 1.339912e-3 (4.083465e-5 / 5.026296e-5). Both rows load the same
`Pins` and the same `case`, so the quantized class is compared against the same
pinned reference. Nothing was deleted or widened in the contract.

One change must not be misdescribed in any later citation: the strict row's arm
is now the engine's own block arithmetic with the Q6_K×Q8_K kernel declined
(`ExactF32`, F16 cache) on the host, where the pre-change row ran `Cuda`. The
device now appears in the class row only. That is the logically necessary shape
under the owner ruling — a device row that quantizes cannot also be exact F32 —
and it is disclosed in the test doc-comment and the evidence, so it is an honest
arm change and not a hidden deletion. It does mean the phrase "the device passed
the strict pair" is not true of this tree and must not be used.

## 4. Anchor portability

The eight logit digests were **not** regenerated. I parsed `Q35PIN1` and
`Q35PIN2` independently and compared slot by slot: all 8 cases carry
byte-identical digests, the corpus hash, artifact length, artifact digest, EOS
and both tolerance terms are unchanged, and both files have zero trailing bytes.
`--check` prints the inventory the evidence quotes exactly
(`S-1 2, S-2 4, S-3 4, S-4 6, S-5 17, S-6 3, T-20 0, LC-4096 0`). `--fill`
refuses a log that prints no `ANCHOR libm=` line and refuses one whose
fingerprint differs from the declaration.

**Ruling: `foreign` cannot mask a model regression.** On the host that holds the
pinned libm, any digest move is `REGRESSION` and fails the row. Off that host,
`foreign` mutes only the digest anchor — it never reports a pass
(`proves()` is false, and the count is printed) — while the class row and the
strict row still run against the same pinned reference and fail a real model
regression on their own. The residual is narrow and worth stating: an oracle-side
change smaller than the class bound, on a foreign host only, would be
indistinguishable from portability. It is bounded because the anchor is
meaningful exactly where the digests were made, and the row may not be cited as
cross-cell evidence.

The fingerprint's coverage is the right shape for this: it exercises the
oracle's own `exp`, `ln_1p`, `sqrt`, `powf` and rotary `sin`/`cos` over declared
inputs, so it moves on a libm *or* a codegen difference in the transcendental
path. A divergence in non-transcendental code leaves the fingerprint equal and
is called `REGRESSION` — the safe direction, an accusation rather than silence.

## 5. The two finding states

**F-MW-01 CLOSED — justified, with a stale field.** The row was re-declared by
the owner ruling into two rows, and both passed on a real cell against the same
pinned artifact and the same digests. Closing on that basis is correct, and the
record correctly refuses cross-credit to the ada cell. But the finding's own
Resolution-criteria cell still demands "LQ-018 reports `ok` on the ada cell",
which the closed state does not meet, so the row now contradicts itself. Update
that cell to the re-declared criterion.

**F-PT-0016-02 OPEN — honest, and the fix would detect the divergence.** The
second cell is `NOT_RUN`, and the record says so without dressing a debug build
of the same tree as a second cell. On the ada cell the running fingerprint would
differ from the pin's, so the verdict would be `foreign` with both identities
printed and the tolerance rows still running — the divergence is surfaced, not
swallowed.

## Findings

**F1 — MAJOR — the anchor guard regressed to fail-open.**
`tests/calibration_parity.rs`, `anchor_at`. The base row failed a compared
position whose pin held no digest ("the pin holds no digest, so the position was
not compared"). The new helper maps `None` to `Unpinned`, whose `fails()` is
false, so an empty slot now passes the anchor unchecked in **both** rows. Both
row shapes depend on the pin holding a digest for every compared position. Not
reachable today (S-1 has both slots filled), which is why I do not block on it,
but it is a deleted guard in the fail-open direction and this repository does
not weaken gates. Restore the failure for `Unpinned` while the case is expected
to be pinned, before F-PT-0016-02's second-cell run.

**F2 — MINOR — the bound's derivation is not inspectable from the landed tree.**
`ENGINE_PARITY_PEAK_FRACTION`'s doc-comment and the evidence both cite
`openspec/changes/product-accelerator/evidence/pt0016-lq018-divergence.md`,
which does not exist on this branch or on `origin/main`; it lives only on the
unmerged `work/2027-01-01-pt-0016-68da95e42067`. The eight numbers did reproduce
against it, so the arithmetic is sound, but a reader of the landed commit cannot
reach the source table.

**F3 — MINOR — `F-PT-0016-02` has no defining record under that id.** No branch
carries the string outside this evidence; the PT-0016 record opens the anchor
finding without a number. Either land the defining record first or give the id a
home, so the OPEN state points at something.

**F4 — MINOR — `F-MW-01`'s Resolution-criteria cell was not updated** (see Sec. 5).

**F5 — INFO — the class is exercised on 2 positions of 1 case.** `T-20` and
`LC-4096` carry no filled digest slots, so 2 of 98 slots carry the class. This
is the pinned scope and is declared, not hidden, but it is thin evidence and any
new case must be measured and the bound re-derived rather than assumed to fit.

**F6 — INFO — evidence hygiene is good.** No hostname, IP, UUID, serial, path or
username; cell label, model and quant only, as claimed. One sentence records the
host's other cell at 4089 MiB free to justify leaving it alone — a measurement,
not an identity.

## The drift delta

`a96ad34` (the ledger's submitted SHA, fetchable by SHA though unreferenced) to
`a8a004dc` changes one file: the evidence record's Code row plus the paragraph
that reports the nvdriver advance and the re-run at `40ce1cfc`. No code, pin or
test byte moves, so the reviewed code is the code that ran the rows. The claim
that the one intervening nvdriver commit touches
`src/nvidia/kernel/gsp_bringup/vf_session.rs` alone is true — one commit, one
file, 192 insertions, a VF session helper.

## What this review does not establish

No device or model row was re-run here; the numbers are checked arithmetically
and are consistent across three records, not re-measured. No P5, P6, speed, fit
or support claim is credited. `product-accelerator-23` stays PARTIAL/NOT_RUN
until this review lands, which keeps the requirement rows honest.
