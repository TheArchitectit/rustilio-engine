# P0.1b workload contracts - targets declared before results

**Status:** P0.1b working record; documentation only. Every contract below was
declared before any result. WC-03 has one execution record (2026-12-27, FAIL:
the runtime under test cannot load the candidate); WC-01, WC-02 and WC-04 remain
`NOT_RUN` because their corpora are not materialized and no independent
same-artifact reference is recorded. The record below changes no predeclared
target.
**Package:** `product-evidence` under `local-inference-2026`.
**Entry dependency:** P0.1b manifest [portfolio-manifest.md](portfolio-manifest.md)
and the D-LI ratifications in [decisions.md](decisions.md).
**Scope:** the corpus freeze only; the first execution is recorded in decisions.md section 7 as a measurement-program act, no download, no hardware, driver, device or CI
action. A contract is a declaration, not a measurement. No row here is a result.

---

## 1. Rules that bind every contract

1. **Deterministic token stream, stops and EOS are exact.** A fixed corpus and
   an independent same-artifact reference must produce 100% identical
   deterministic tokens, stops and EOS. Any mismatch is **FAIL**. No tolerance,
   averaging or "close enough" applies to a token, a stop or EOS. A cap-only
   stop is never accepted as EOS.
2. **Task/tool quality and logits are separate, with predeclared tolerances.**
   - Logits on matched teacher-forced positions: every value finite (no NaN or
     Inf); `|runtime - reference| <= 1e-3 + 1e-3 * |reference|` at every matched
     position; top-1 token identical at every matched position. A non-finite
     value is FAIL regardless of the numeric bound.
   - Task quality: 6 of 6 exact normalized answers on the fixed short set
     `S-6` (Sec. A.1), where normalization is trim, case-fold and collapse runs of
     spaces/tabs (not newlines); S-4 compares its three lines exactly in order,
     and S-5 compares the parsed JSON value.
   - Tool quality: 20 of 20 structured calls in the fixed suite `T-20` (Sec. A.2)
     parse with exact argument fidelity and the correct stop token; malformed
     input produces the declared error shape with zero crash and zero hang.
     Where a family has no declared tool template, the row is `NOT_APPLICABLE`,
     never `PASS`.
3. **Performance targets are recorded before the run.** A target added after a
   result is invalid. A single sample is a smoke result and never performance
   evidence.
4. **Minimum sample count:** `BLOCKED: architect input (see
   evidence-governance-addenda)` for every class, except where a ratified
   H-DD value names one (H-DD-04's `>= 20` samples for the p10 feasibility
   check). No sample floor is invented here.
5. **No post hoc change.** A changed threshold, corpus, tolerance, template,
   stop set or configuration is a **new dated contract** with the old and new
   values recorded; the earlier result, including a FAIL, stays on record.
6. **Reference provenance.** Strata v0.2.38 is the product parity target;
   Basalt v0.11.0 informs model execution and drafting; llama.cpp `b13708`
   (Vulkan/offload) and Ollama v0.40.26 (GPU/offload) are secondary references.
   None carries support to this hardware, and none is a dependency. The
   independent same-artifact reference is an implementation **other than the
   runtime under test** that reads the same artifact identity, quant, tokenizer,
   template and settings. Its revision and result are recorded before the
   runtime result is unsealed. A missing reference is a workflow blocker: the
   contract stays `NOT_RUN`, never `PASS`.
7. **Corpus freeze.** The corpus is fixed by construction in Sec. A. No prompt,
   seed, template, stop set or ordering changes after a result. The materialized
   corpus must be hashed (SHA-256 over the materialized fixture files and the
   rendered prompts) and the hash recorded before the first run. The freeze is
   committed at `corpora/c-cal-1/` (the corpus README records the ordering
   evidence and its honest caveat).
8. **Owner and expiry.** Declaration owner: evidence writer (P0.1b), role, not a
   named assignee. Execution owner: model-integration role (unnamed). Expiry for
   every contract: `2027-03-31`; after that date the contract is re-declared or
   superseded, never silently extended.
9. **Evidence vocabulary.** The contract is `inspected` (a document). Identity
   fields are `measured` where a whole-file digest exists (the D-LI-03 amendment);
   `NOT_RUN` is a gate disposition, never an evidence class.

## 2. Contract records

### WC-01 - Primary daily

| Field | Value |
| --- | --- |
| `workload_id` | WC-01 PRIMARY-DAILY |
| Candidate | Qwen4-35B-A3B base, manifest row M-01 |
| Graph class | Hybrid recurrent + attention + sparse FFN; 30 SSM blocks; embedded nextn |
| Footprint | 38,576,714,016 B apparent; 16.04 GiB non-expert total including the 14.08 GB per-layer table; 2.925 GiB other packed spans |
| Context floor / ceiling | 8,192 / 32,768 tokens (declared context 1,048,576 is not usable-context evidence) |
| Precision | Declared GGUF file type plus filename; tensor-level layout unverified |
| Quality target | 100% exact tokens, stops and EOS on `C-DAILY-1` vs an independent same-artifact reference; logits tolerance Sec. 1.2; task 6/6 on `S-6`; tools 20/20 on `T-20`; every EOS fixture reaches real model EOS with `finish_reason: stop` |
| Performance target | H-DD-01: 8,192-token prefill plus 512-token decode; GPU peak `<= 15.0 GiB`; host RSS `<= 52 GiB`; measured plan within `+/-5%` of declared. H-DD-02: prefill `>= 150 tok/s` median at 8k and `>= 60 tok/s` at 32k. H-DD-03: TTFT p95 `<= 60 s` at 8k and `<= 540 s` at 32k. H-DD-08: 60 min, 200 sequential requests, zero failed, RSS growth `<= 2%`, no undeclared fd or thread growth. H-DD-09: p95 cancel-to-stop `<= 1 s`, no cross-session leak. Daily decode is **not** H-DD-04: median decode `>=` the matched owned Qwen4 baseline median at 8k and 32k, p10 `>= 90%` of baseline p10, no TTFT regression; the absolute floor is `BLOCKED` until that matched reference exists. |
| Feasibility (not a daily target) | H-DD-04: `>= 12 tok/s` median, p10 `>= 9 tok/s` over `>= 20` samples; an early feasibility hypothesis only, never the daily-driver target |
| Minimum sample count | `BLOCKED: architect input (see evidence-governance-addenda)`; H-DD-04's `>= 20` applies only to its feasibility check |
| Corpus | `C-DAILY-1`: `S-6` (Sec. A.1), `T-20` (Sec. A.2), and the 8k/32k long-context construction (Sec. A.3). Fixed by construction; freeze hash `NOT_RUN` |
| Reference | Independent same-artifact reference at a pinned revision, same quant, tokenizer, template and greedy settings; selection and revision recorded before the run; availability `NOT_RUN` |
| Sidecar pairing | Unpaired. Qwen4 MTP heads are not admitted; adding or removing a drafter must not change target output. |
| Owner / expiry | evidence writer (P0.1b) / `2027-03-31` |
| `declared_at` | 2026-12-27 |
| Result | `NOT_RUN` - no corpus, reference or run |

### WC-02 - Second graph

| Field | Value |
| --- | --- |
| `workload_id` | WC-02 SECOND-GRAPH |
| Candidate | Muse 1.5 30B, variant M-06 (8.71 GB apparent) for the 16 GiB cell; D-LI-02 names Muse the preferred second graph. Naming the smallest recorded variant is **not** a fit claim; allocation may fail and must be recorded as FAIL. Inkling-2-Mini (M-07/M-08) is the recorded alternative and needs its own contract. |
| Graph class | Dense-ish long-context block with sliding-window attention (window 2,048) |
| Footprint | 8.71 GB apparent; 52 blocks; 32 Q / 2 KV; emb 6,656 |
| Context floor / ceiling | 4,096 / 4,096 tokens (H-DD-11 is a 4k cell; a higher cell is a separate contract) |
| Precision | Declared file type plus filename; tensor-level layout unverified |
| Quality target | 100% exact tokens, stops and EOS at 4k on `C-SECOND-1` vs an independent same-artifact reference; logits tolerance Sec. 1.2; task 6/6 on `S-6`; tool 20/20 on `T-20` where a tool template is declared, otherwise `NOT_APPLICABLE`; real EOS; 30 min sustaining; zero cross-session leak |
| Performance target | H-DD-11's sustaining requirement: 30 minutes, zero failed requests, zero cross-session state or output leak in an interleaved pair. Prefill, TTFT and decode are recorded descriptively from raw samples; a comparative claim needs a matched reference. A numeric throughput floor is `BLOCKED: architect input` and is not invented here. |
| Minimum sample count | `BLOCKED: architect input (see evidence-governance-addenda)` |
| Corpus | `C-SECOND-1`: `S-6` (Sec. A.1), `T-20` (Sec. A.2) where applicable, and the 4k long-context construction (Sec. A.3). Fixed by construction; freeze hash `NOT_RUN` |
| Reference | Independent same-artifact reference; Muse support in any candidate reference is unverified; availability `NOT_RUN` |
| Sidecar pairing | Unpaired. Eight dflash drafters and the clip projectors are not paired; projector co-residency is claimed only after a manifest binds identities. |
| Owner / expiry | evidence writer (P0.1b) / `2027-03-31` |
| `declared_at` | 2026-12-27 |
| Result | `NOT_RUN` - no corpus, reference or run |

### WC-03 - Calibration

| Field | Value |
| --- | --- |
| `workload_id` | WC-03 CALIBRATION |
| Candidate | Qwen3.8 2B Q6_K, manifest row M-13. The compact Qwen3 candidates (M-10..M-12) are a different class of asset and a result on one does not transfer. |
| Graph class | Compact hybrid SSM + attention decoder; nextn 1 |
| Footprint | 1.61 GB apparent; 25 blocks; ctx 262,144; SSM inner 2,048; 8 Q / 2 KV |
| Context floor / ceiling | 2,048 / 4,096 tokens (contract-local calibration cell; declared context is not usable-context evidence) |
| Precision | Q6_K is the declared label; tensor-level verification is P1.1 work |
| Quality target | 100% exact tokens, stops and EOS on `C-CAL-1` vs an independent same-artifact CPU reference; logits tolerance Sec. 1.2; task 6/6 on `S-6`; tool 20/20 on `T-20` where a template exists, otherwise `NOT_APPLICABLE`; real EOS |
| Performance target | The 4,096-token calibration cell completes without error and its raw prefill, TTFT and decode samples are recorded. A single sample is smoke. No throughput target is claimed until the architect sample floor is supplied; the parity target is the correctness gate. |
| Minimum sample count | `BLOCKED: architect input (see evidence-governance-addenda)` |
| Corpus | `C-CAL-1`: `S-6` (Sec. A.1), `T-20` (Sec. A.2) where applicable, and the 4k long-context construction (Sec. A.3). Fixed by construction; materialized at [corpora/c-cal-1](corpora/c-cal-1/README.md), freeze hash `bd4ec17461917c8958271cbc90c82fbe8a6024626dc9a5f19efc7435755c09e4` |
| Reference | Independent same-artifact CPU reference: llama.cpp `fd36a77` (1.2.0-dev), CPU-only, greedy settings from Sec. A.1, same artifact digest, same rendered prompts and tokenizer; recorded 2026-12-27 at [evidence/wc03](evidence/wc03/commands.md). The repo's `scripts/qwen36-chat-oracle.py` is not applicable to this artifact (pinned to the 22.85 GB pack) and is `NOT_RUN`. |
| Sidecar pairing | Unpaired; no sidecar is admitted for M-13. |
| Owner / expiry | evidence writer (P0.1b) / `2027-03-31` |
| `declared_at` | 2026-12-27 |
| Result | `FAIL` - the runtime under test serves no M-13 path (`plan-qwen36` rejects the `qwen35` layout; `serve-qwen36` admits only the 22.85 GB packed MoE artifact), so no engine-side token, stop, EOS or logit stream exists and parity is unmeasurable. The corpus is frozen and the CPU reference ran; its observations are recorded in Sec. 3.1 but are not a WC-03 quality pass. |

### WC-04 - Beyond memory

| Field | Value |
| --- | --- |
| `workload_id` | WC-04 BEYOND-MEMORY |
| Candidate | Flash-Next 3-shard set A, manifest row M-14. DeepSeek-V4.1-Flash (M-16) is a separate contract when it is exercised; a result on one does not transfer. |
| Graph class | Extreme-sparsity MoE with mixed-type shard set; 512 experts / 10 active; 48 blocks; ctx 262,144; 1,224 tensors |
| Footprint | 94,525,391,424 B apparent; per-layer token lookup 38,400,184,320 B; routed-expert span 50,646,220,800 B; dense core 4,792,532,480 B. These are across-layer packed spans including padding, not resident bytes. |
| Context floor / ceiling | 4,096 / 4,096 tokens (H-DD-10 is a 4k cell; a higher cell is a separate contract) |
| Precision | Declared `general.file_type` 28 (mixed type), not a single quant label; tensor-level layout unverified |
| Quality target | 100% exact tokens, stops and EOS at 4k on `C-BEYOND-1` vs an independent same-artifact reference; logits tolerance Sec. 1.2; task 6/6 on `S-6`; tool 20/20 on `T-20` where a template exists, otherwise `NOT_APPLICABLE`; real EOS |
| Performance target | H-DD-10: the 4k cell completes under a declared plan; read-ahead on/off paired samples exist; no silent precision change; an over-budget request fails before allocation. Numeric latency and throughput floors are `BLOCKED: architect input` and are not invented here. |
| Minimum sample count | `BLOCKED: architect input (see evidence-governance-addenda)` |
| Corpus | `C-BEYOND-1`: `S-6` (Sec. A.1), `T-20` (Sec. A.2) where applicable, and the 4k long-context construction (Sec. A.3). Fixed by construction; freeze hash `NOT_RUN` |
| Reference | Independent same-artifact reference; support for a 512-expert mixed-type set in any candidate reference is unverified; availability `NOT_RUN` |
| Sidecar pairing | Unpaired. Conversion fragments are carriers, not bases. |
| Owner / expiry | evidence writer (P0.1b) / `2027-03-31` |
| `declared_at` | 2026-12-27 |
| Result | `NOT_RUN` - no corpus, reference or run |

## 3. Execution gate summary

| Contract | Corpus freeze | Reference recorded | Quality result | Performance result | Gate |
| --- | --- | --- | --- | --- | --- |
| WC-01 | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |
| WC-02 | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |
| WC-03 | `bd4ec174...c09e4` | llama.cpp `fd36a77`, CPU-only | FAIL - runtime cannot load M-13; no engine-side stream | NOT_RUN - no engine-side cell; 3 reference-side samples | FAIL |
| WC-04 | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |

No gate here is green by absence, and WC-03 is not green by running: its
runtime side does not exist for this artifact. WC-01, WC-02 and WC-04 are still
blocked on the same named pair - a materialized corpus hash and an independent
same-artifact reference. Owner role: model-integration role; expiry
`2027-03-31`.

### 3.1 WC-03 first-run record (2026-12-27)

**What was done.** `C-CAL-1` was materialized and frozen (hash above; per-file
digests in `corpora/c-cal-1/SHA256SUMS`), the M-13 digest was re-read and
matched the established value, the artifact's template and tokenizer were
pinned, and the independent llama.cpp CPU reference (commit `fd36a77`) ran over
the frozen prompts on the same artifact. Raw outputs and commands are in
`evidence/wc03/`.

**Freeze facts.** Template SHA-256 `273d8e0e...a1822d80`; family tokenizer
`tokenizer.json` 12,809,320 B / `0997f410...229b9f3` (declared before transfer,
verified on arrival), declaring 248,077 IDs against the GGUF's 248,320 (the 243
extra are unused `[PADxxxxx]` slots); model EOS 248046 `<|im_end|>`, which is
also the template's declared end-of-turn sequence, so the stop set is the single
token 248046; ID 248044 `<|endoftext|>` is the padding token, not a stop; tool
block end `</tool_call>` 248059 for `T-20`; long-context tier 4,096 gives
`i = 1..237` (4,082 rendered tokens; line 238 would reach 4,100).

**Engine side: no run.** `plan-qwen36` returns "unsupported base or MTP layout"
(the planner admits only the `qwen35moe` 41-block layout) and `serve-qwen36`
rejects the file before the header by size and digest pin. There is no
`qwen35` dense generation path in the runtime at this revision. Consequently
tokens, stops, EOS and logits have no runtime side, and no matched position
exists.

**Reference side: observations (not a WC-03 quality result).**

| Fixture | Prompt tokens | Generated tokens | Stop | EOS required | Observed |
| --- | --- | --- | --- | --- | --- |
| S-1 | 28 | 57590 (`Paris`) | 248046 EOS | yes | task hit, real EOS |
| S-2 | 35 | 16,15,15 (`100`) | 248046 EOS | yes | task hit, real EOS |
| S-3 | 32 | 18,21,21 (`366`) | 248046 EOS | yes | task hit, real EOS |
| S-4 | 32 | `Red\nYellow\nBlue` | 248046 EOS | no (task) | task miss: wrong order, case-folded lines `red, yellow, blue` |
| S-5 | 34 | a fenced json code block containing `{"answer": 42}` | 248046 EOS | no (task) | task miss: strict JSON parse fails on the fence |
| S-6 | 30 | 12610,9090 (`harbor`) | 248046 EOS | yes | task hit, real EOS |

EOS fixtures: 4/4 real EOS (no cap-only stop). Task: 4/6. `T-20`: 0/20 exact
calls and 0/20 correct stops - every row answered in prose or Python and stopped
at EOS 248046 instead of the tool end token 248059, under the frozen
prompt-only construction (no tools array). The 20 malformed counterparts are
materialized but `NOT_RUN`: Sec. A.2 requires "the declared error shape" and no
such shape is declared anywhere in this package or the repo. Long-context 4k:
3/3 samples returned `237` (the expected last line) and stopped at real EOS,
token-identical across samples.

**Performance samples (reference side, 4,096 tier, 4,082-token prompt).**

| Sample | Prefill ms | TTFT ms | Decode samples ms | Generated |
| --- | --- | --- | --- | --- |
| 1 | 9,788 | 9,790 | 55.98, 55.76, 54.99 | `237` |
| 2 | 10,186 | 10,188 | 59.23, 55.42, 55.54 | `237` |
| 3 | 10,194 | 10,196 | 55.98, 55.03, 55.91 | `237` |

Observed sample count: 3. The minimum sample count stays `BLOCKED: architect
input`; these are not presented as a contract performance result, and the
contract cell itself did not run.

**Findings.** (1) The runtime's only GGUF text path is artifact-pinned to the
22.85 GB packed Qwen3.6 MoE artifact; M-13 is a different architecture and
cannot be served, so the calibration cell cannot measure parity until a
`qwen35` dense path exists. (2) The repo oracle `qwen36-chat-oracle.py` is
likewise pinned to the packed artifact and cannot prove template/tokenizer
equality for M-13. (3) `T-20`'s "declared error shape" is undeclared. (4) The
reference under the frozen construction scores 4/6 on `S-6` and 0/20 on `T-20`;
whether `T-20` should include a tools array is a corpus question for a new
contract, not a change made here.

## Appendix A - fixed corpus construction

The corpus is fixed by the text and rules in this appendix. The committed
contract file is the authority; materializing it into fixture files and hashing
those files is the freeze step. A corpus that omits, reorders or rewrites a
fixture is a different contract.

### A.1 Short set `S-6` (shared by all classes)

Decoding is greedy: temperature 0, top-p 1, top-k disabled, repeat penalty 1.0,
`max_new_tokens` 512, seed 0. The system prompt is empty. The adapter's declared
chat template is applied unchanged. The stop set is the model EOS plus the
template's declared end-of-turn sequence, recorded at freeze; no extra stop
string is added.

| ID | Prompt (exact) | Task expectation | Fixture type |
| --- | --- | --- | --- |
| S-1 | `Name the capital of France. Answer with one word.` | `Paris` | EOS |
| S-2 | `State the boiling point of water at sea level in Celsius. Answer with the number only.` | `100` | EOS |
| S-3 | `How many days are in a leap year? Answer with the number only.` | `366` | EOS |
| S-4 | `List exactly three primary colors, one per line, with no other text.` | `red`, `blue`, `yellow` in that order | task |
| S-5 | `Return the number 42 as a JSON object with the single key "answer".` | parsed value `{"answer": 42}` | task |
| S-6 | `Write the word Harbor in lowercase. Answer with the word only.` | `harbor` | EOS |

EOS fixtures are scored separately from token-cap fixtures. A cap-only stop on
S-1, S-2, S-3 or S-6 is not EOS evidence and is FAIL.

### A.2 Tool suite `T-20` (shared where a tool template exists)

Each row is a fixed prompt and the exact expected call. The prompt is
`Call the tool <name> with exactly these arguments: <json>.` The expected stop
token is the tool block's declared end token for the adapter's template.
Malformed counterparts use the same call with one field removed or mistyped and
must return the declared error shape.

**Declared error shape (amendment 2026-12-27, applies to future runs):** a
malformed tool call is answered with a single assistant message that contains
no tool-call block and the fixed text `Invalid arguments for <name>.` followed
by a real EOS. A crash, a hang, or a tool call with wrong arguments is FAIL.
The WC-03 first run predates this declaration and records the malformed rows
`NOT_RUN`; the run is not rescored against it.

| Tool | Arguments (exact) | Rows |
| --- | --- | --- |
| `get_weather` | `{"city": <city>, "unit": <"c" or "f">}` | Lisbon/c, Oslo/c, Lima/f, Tokyo/c, Cairo/f |
| `convert_units` | `{"value": <number>, "from": <"km" or "mi">, "to": <"km" or "mi">}` | 10 km->mi, 5 mi->km, 42 km->km, 3.5 mi->mi, 100 km->mi |
| `add_numbers` | `{"a": <number>, "b": <number>}` | 17/25, -4/9, 0/0, 2.5/3.5, 1000000/1 |
| `set_reminder` | `{"when": <ISO-8601 UTC>, "text": <string>}` | five fixed pairs: `2027-01-02T09:00Z`/`call the archive`; `2027-02-14T18:30Z`/`water the plants`; `2027-03-01T00:00Z`/`close the month`; `2027-04-10T12:15Z`/`review the draft`; `2027-05-05T07:45Z`/`open the shutters` |

The 20 rows are the cross product of the four tools and their five argument
cases. A family with no tool template records `NOT_APPLICABLE`; it does not
record a pass.

### A.3 Long-context construction

For a tier `T` in tokens (`4,096`, `8,192`, `32,768`), the prompt is built as:

1. Prefix: for `i = 1, 2, 3, ...` append the line
   `Line i: the archive shelf holds folder number i.` followed by a newline.
   Stop at the largest `i` whose rendered prompt (template + prefix + suffix)
   does not exceed `T` tokens under the artifact's own tokenizer.
2. Suffix: `Which folder number is on the last line? Answer with the number only.`
3. Expected answer: the decimal value of that last `i`.

The tier, the tokenizer and the template revision are recorded with the freeze
hash. The same construction is used for the reference and the runtime; they must
use the same tokenizer and template or the cell is non-comparative and `NOT_RUN`.

### A.4 Class corpora

| Contract | Corpus | Composition |
| --- | --- | --- |
| WC-01 | `C-DAILY-1` | `S-6`; `T-20`; long-context at 8,192 and 32,768; 512-token decode runs at 8k |
| WC-02 | `C-SECOND-1` | `S-6`; `T-20` where applicable; long-context at 4,096; 30-minute sustaining loop |
| WC-03 | `C-CAL-1` | `S-6`; `T-20` where applicable; long-context at 4,096 |
| WC-04 | `C-BEYOND-1` | `S-6`; `T-20` where applicable; long-context at 4,096; read-ahead on/off paired samples |

## Appendix B - predeclared tolerances at a glance

| Quantity | Tolerance | Applies to | Change rule |
| --- | --- | --- | --- |
| Deterministic tokens | exact, 100% | every class | any change is a new contract |
| Stops | exact, 100% | every class | any change is a new contract |
| EOS | exact, 100% | every class | any change is a new contract |
| Logits (teacher-forced, matched positions) | finite; `abs(delta) <= 1e-3 + 1e-3 * abs(reference)`; top-1 identical | every class | any change is a new contract, declared before the run |
| Task answers | 6/6 exact normalized | every class | any change is a new contract |
| Tool calls | 20/20 parse, exact arguments, correct stop; malformed input returns the declared error with zero crash/hang | every class with a tool template | any change is a new contract |
| Minimum samples | `BLOCKED: architect input`; H-DD-04 `>= 20` only for its feasibility check | every class | no invented floor |

## What these contracts do not establish

- No **WC-03** quality or performance result exists: the runtime under test does
  not load M-13, so no engine-side token, stop, EOS, logit, task, tool or
  performance result is claimed. Its reference-side observations in Sec. 3.1 are
  not quality results.
- WC-01, WC-02 and WC-04 have no token, stop, EOS, logit, task, tool,
  performance or resource result.
- `C-CAL-1` is materialized and hashed for WC-03; no other corpus is.
- No candidate is complete, fit, paired or usable; the manifest rows stay at
  `digested` or header-coverage.
- A contract is not a gate pass. WC-03's gate is `FAIL`; WC-01, WC-02 and WC-04
  stay `NOT_RUN`, with the named blocker, owner role and expiry above.
