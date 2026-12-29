# Independent review — PT-0003 / SL-0007, P2.1a text contract

**Commit:** `794778d825d3aa47ea0b0ca6f1168c23d7daa921` (base `51dca38`)
**Reviewer:** claude-lead, independent of the writer.
**Verdict:** changes required before acceptance. The corpus, the independent
render/token/stop oracle and the versioned schema are sound and pass; two
declared measurements are contradicted by the pack record this repository
already holds, and one rejection class is marked retryable against the design.

No task box is ticked by this review. No tag, no main merge.

## Findings, most severe first

### 1. HIGH — `pack-M-13.json` declares 248044 as an additional stop, but the M-13 record says it is not a stop
`openspec/changes/product-loopback/contracts/pack-M-13.json:33` sets
`"additional_stop_ids": [248044]`, and the evidence repeats it as measured:
`evidence/p21a/00-summary.md:28` ("additional stop 248044") and
`contracts/README.md:32`. The M-13 freeze this repository already holds says the
opposite. `openspec/changes/product-evidence/workload-contracts.md:182-184`:
"model EOS 248046 `<|im_end|>` ... so the stop set is the single token 248046;
ID 248044 `<|endoftext|>` is the padding token, not a stop."
`openspec/changes/product-evidence/corpora/c-cal-1/README.md:53-56` repeats it:
"the stop set is the single token 248046. ID 248044 ... is the artifact's
padding token, not a stop." The portfolio manifest M-13 row
(`product-evidence/portfolio-manifest.md:143`) names only EOS/end-of-turn 248046
and never 248044 as a stop. So 248044 is a fabricated stop pin, presented as
measured, against a contract requirement whose whole point is that the stop set
is derived from the pinned revision. The oracle propagates it:
`tests/test_text_contract.py:134-137` treats any table id in `(248046, 248044)`
as an EOS literal in `scan_stop`.
**Smallest honest fix:** set `additional_stop_ids` to `[]` for M-13 (or move
248044 to `unmeasured` with its source), correct the summary.md:28 and
README.md:32 prose, and drive `scan_stop`'s EOS set from the contract's
`specials`, not a hardcoded `(248046, 248044)`.

### 2. MEDIUM — `inference_failure` is marked retryable, against the design's single retryable class
`contracts/rejection-rules.v1.json:21` sets `"inference_failure": {"status":
503, "outcome": "failed", "retryable": true}`, and
`tests/test_text_contract.py:334-338` enforces it (the retryable set includes
`inference_failure`), even though the test is named
`test_only_the_overload_class_is_retryable`. The rules file's own note
(line 3) says the classes are "the design.md admission table", but
`design.md:19` designates exactly one retryable class: "429 for a full queue or
transient capacity contention, the documented retryable class". design.md:9
keeps `failed` outside `RejectClass { retryable, unsupported }`. A 503 is a
`failed` terminal outcome, not a retryable rejection. Marking it retryable is an
unsupported pin that also makes the test's own name false.
**Smallest honest fix:** set `retryable: false` for `inference_failure`, drop it
from the retryable set in the test, or record the divergence from design.md:19
in the design before asserting it.

### 3. LOW — a null field is presented as measured: `tool_dialect.style`
The schema description (`contracts/text-contract.schema.v1.json:5`) and the
register's pin rule (`contracts/README.md`, "Pin rule") require every null field
to be listed in `unmeasured`. `tool_dialect.style` is null in all three
contracts (`pack-M-01.json:47`, `pack-M-06.json:46`, `pack-M-13.json:49`) and is
listed in none of the `unmeasured` arrays. The guard that claims to enforce this,
`tests/test_text_contract.py:274-285`, only inspects `template.sha256`, so it
cannot catch the omission.
**Smallest honest fix:** add `tool_dialect.style` to each `unmeasured` array, or
enumerate every null field in the guard test.

### 4. LOW — `RUNNABLE` for M-13 reads as a pass while every real row is NOT_RUN
`tests/test_text_contract.py:421-424` asserts `oracle_status(M-13) ==
"RUNNABLE"`, while the summary and register record all three real-pack rows,
M-13 included, as NOT_RUN (summary.md oracle table; README.md oracle table;
`test_unmeasured_packs_are_not_run_with_a_named_blocker`). The predicate is
"contract has enough pinned to be allowed to run", which is coherent, but the
test name `test_calibration_contract_is_runnable` beside a NOT_RUN evidence row
invites a reader to take it as an executed result.
**Smallest honest fix:** rename the predicate/test to a readiness predicate
(e.g. `..._is_admissible_for_the_oracle`) so "runnable" is not mistaken for a run.

### 5. LOW — the tool result round-trip fixture has no oracle check
`contracts/tool-dialect.v1.json:24-33` (TD-02) carries a `re_render` expectation,
but no test binds it; `ToolDialect` exercises only `complete[0].assistant_text`
and `malformed`. The "result is rendered back under the same pack template" half
of the product-loopback-05 scenario therefore has data but no check.
**Smallest honest fix:** add one assertion comparing `render_chatml` on the tool
result to TD-02's `re_render.rendered`.

## What here is not production quality

The oracle, corpus and schema are production quality and the suite passes
cleanly. What is not: a stop pin (248044) is asserted as measured while the
repository's own M-13 freeze says that id is the padding token, not a stop, and
the advisory oracle hardcodes the same wrong stop set; and a 503 inference
failure is given retry semantics the design explicitly withholds from every
class but 429. Both are exactly the "guessed contract" the sprint plan forbids
(`sprint-plan.md:19`). The lower findings are omissions in the unmeasured ledger
and untested fixtures, not fabrications.

## Read-only gates run

- `python3 -m unittest tests.test_text_contract -v` — 19 tests, `OK` (reproduced).
- `python3 scripts/check-openspec-sync.py` —
  `gate-report: openspec-sync OK — 22 checked; subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790`.
- `python3 scripts/collaboration.py check` —
  `gate-report: claim-ledger OK — 20 parents; 21 partitions; 0 finding(s)`
  (tip `e58971c02c24` at review time; the evidence file's `8192cc4fc4ec` is the
  earlier tip, expected ledger drift, no finding).
- `python3 scripts/check-product-plan.py` — `59 error(s), 0 warning(s)`,
  none naming `product-loopback` (reproduced; matches 01-gates.txt).
- Sensitive-data scan of added lines — no hostname, username, path, serial,
  device/inode or private IP; D-REV-1 clean.
- Task boxes — none ticked; `tasks.md` unchanged by this commit.

## Re-review 2026-12-29 — 555dd615d3de54cd6d7474a8ab78d96140f8ee45

Resubmitted on top of review commit `3637803`. Every finding above was tested
against the pushed tree, not taken from the writer's prose. All five close.

| # | Finding | Status | Evidence reproduced |
| --- | --- | --- | --- |
| 1 | M-13 pinned 248044 as a stop | CLOSED | `pack-M-13.json:33` now `"additional_stop_ids": []`; `contract_stop_ids` (`tests/test_text_contract.py:132-139`) derives the set from `specials`; `test_the_oracle_stop_set_comes_from_the_contract` asserts it equals `{248046}`. Prose in `00-summary.md:28` and `contracts/README.md:32` now names only "the single token 248046". |
| 2 | 503 `inference_failure` retryable | CLOSED | `rejection-rules.v1.json:21` now `"retryable": false`; the retryable set in `tests/test_text_contract.py:349-351` is exactly `queue_full` and `capacity_contention`, matching `design.md:19`. |
| 3 | `tool_dialect.style` null but unlisted | CLOSED | Added to `unmeasured` in `pack-M-01.json:60`, `pack-M-06.json:59`, `pack-M-13.json:58`; the guard at `tests/test_text_contract.py:292-297` enumerates every null in template/specials/bounds/tool_dialect and asserts the set is a subset of `unmeasured`. |
| 4 | `RUNNABLE` for M-13 read as a pass | CLOSED | `oracle_readiness` (`:164-172`) returns `ADMISSIBLE`/`NOT_READY`; tests renamed `test_calibration_contract_is_admissible_for_the_oracle` and `test_unmeasured_packs_are_not_ready_and_name_a_blocker`. |
| 5 | TD-02 `re_render` unbound | CLOSED | `test_a_tool_result_renders_back_under_the_same_template` (`:373-379`) renders the tool result through `render_chatml` and asserts the TD-02 prefix. |

**Re-review gates (reproduced run):**
- `python3 -m unittest tests.test_text_contract -v` — 21 tests, `OK`.
- `python3 -m unittest discover -s tests -p 'test_*.py'` — 318 tests, `OK`.
- `check-product-plan.py` — `59 error(s), 0 warning(s)`, none naming `product-loopback`.
- `check-openspec-sync.py` — `openspec-sync OK - 22 checked` (subject/standard digests unchanged).
- `collaboration.py check` — `claim-ledger OK - 20 parents; 21 partitions; 0 finding(s)`.
- Added lines of the rework: ASCII only; no sensitive host data; no task box ticked.

**Verdict:** accepted. The two fabricated/deviant pins are gone, the null ledger
and the fixture binding are closed, and the corpus, oracle and schema are
unchanged and green.
