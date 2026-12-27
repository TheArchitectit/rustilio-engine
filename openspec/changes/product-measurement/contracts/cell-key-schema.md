# P3.1a - cell-key schema and observability map

**Status:** P3.1a working record; documentation only. This schema is declared
before any run. It records no result. `NOT_RUN` in this file is a disposition,
never an evidence class.
**Binds:** the main contract [`measurement-contract.md`](measurement-contract.md)
and the template [`manifest-template.md`](manifest-template.md).
**Requirement:** product-measurement-01 (measurement cells are declared before
execution).

## 1. The cell key

A cell key is the tuple of fields below, written **before the first sample**. Two
results are the same cell only when every field matches. A field that cannot be
observed is recorded as `unverified` or `BLOCKED`; it is never inferred from a
path, filename, size or alias.

| # | Field | What it names | Allowed values / form |
| --- | --- | --- | --- |
| 1 | `model_row` | The portfolio manifest row | `M-01`..`M-16` |
| 2 | `model_identity` | The physical files (backing files, shards) | Manifest identity tuple by row; shard set lists every shard |
| 3 | `quant_label` | Quant as declared | GGUF `general.file_type` plus filename label; tensor-level layout separately flagged |
| 4 | `quant_layout_state` | Whether the tensor layout was verified | `verified` / `unverified` (P1.1 owns verification) |
| 5 | `graph_family` | Graph class | `qwen4exp` / `muse-glimmer` / `qwen35` / `inkling2_loop` / `bailingmoe3` / `deepseek41` |
| 6 | `context_tokens` | Usable-context tier of the run | Integer tier (`4096`, `8192`, `32768`) |
| 7 | `slot_batch` | Slot / batch shape | `single` (batch 1, one slot) unless a cell declares otherwise |
| 8 | `feature_state` | Speculation, KV type, tier policy | Explicit enums; see Sec. 3 |
| 9 | `backend_device_class` | Path and device cell | `cpu-oracle` (test phase), `gpu-16gib-ada-product` (O-REV-9), `gpu-pascal-research` (O-REV-9, never cross-credited) |
| 10 | `page_state` | Cold / warm / unknown | `cold` / `warm` / `unknown` |
| 11 | `build_hash` | Engine revision under test | Full commit SHA + dirty state |
| 12 | `input_hash` | Corpus / rendered-prompt freeze | SHA-256 over the materialized fixtures and rendered prompts |
| 13 | `baseline_ref` | The reproduced same-cell baseline | A same-cell measured record, or an upstream figure labelled `reproduced upstream` |
| 14 | `target` | Predeclared target | A ratified H-DD value or contract value; `BLOCKED` where none exists |
| 15 | `min_samples` | Minimum sample count | Integer, or `BLOCKED: architect input`; H-DD-04 names `>= 20` for its p10 |
| 16 | `stop_rule` | The observed-stop-reason rule | The fixed set in the main contract Sec. 7 |
| 17 | `quality_gate` | The per-model quality gate | `WC-01`..`WC-04` by row, with reference availability and disposition |

## 2. Observability map (Pass: every field maps to an observation)

Each field must map to a concrete observation and exactly one evidence class.
"At run" means the observation exists only once the cell is executed; until then
the field is `NOT_RUN` as a disposition.

| Field | Observation source | Evidence class | Review check |
| --- | --- | --- | --- |
| `model_row` | Portfolio manifest row | `inspected` | Row exists and is digested (not M-10..M-12) |
| `model_identity` | Manifest `(dev, ino, len, mtime, ctime)` + whole-file SHA-256 | `measured` (inherited P0.1b) | Tuple and digest present; shard set lists all shards |
| `quant_label` | Artifact header `general.file_type` + filename | `inspected` | Label recorded; no tensor-level claim |
| `quant_layout_state` | P1.1 tensor-level check | `unverified` until P1.1 | No cell calls an unverified layout verified |
| `graph_family` | Header-declared geometry | `inspected` | Declared geometry, not completeness |
| `context_tokens` | Rendered prompt token count at run, under the artifact tokenizer | `measured` at run | Rendered count recorded; header context is not usable-context evidence |
| `slot_batch` | Run command / manifest field | `inspected` (declaration), `measured` at run | Single-request cell unless declared otherwise |
| `feature_state` | Manifest enums (Sec. 3) | `inspected` | No undeclared speculation, KV type or tier policy |
| `backend_device_class` | Cell class + authorization reference `O-REV-9` | `inspected` | Class named; Ada and Pascal never cross-credited (D-REV-3) |
| `page_state` | Pre-sample page-cache inspection output + threshold + drop method | `measured` at run; `NOT_RUN` now | Cold/warm resolve only from the recorded inspection and threshold |
| `build_hash` | Engine commit SHA + dirty state | `measured` at run | Full SHA recorded; no dirty tree claimed clean |
| `input_hash` | SHA-256 over materialized fixtures and rendered prompts | `measured` at run (freeze) | Freeze hash recorded before the first run |
| `baseline_ref` | Same-cell measured record, or `reproduced upstream` figure | `inspected` now; `measured` when it exists | Baseline declared before the target run; no post-hoc baseline |
| `target` | This contract / ratified H-DD | `inspected` | Target declared before data; no target added after a result |
| `min_samples` | This contract | `inspected` | Integer or `BLOCKED`; a single sample is `smoke` |
| `stop_rule` | the main contract (`measurement-contract.md`) Sec. 7 | `inspected` | Token-cap stop disqualified from decode posting |
| `quality_gate` | WC-01..WC-04 | `inspected` | Gate, reference availability and disposition recorded separately from speed |

A field with no observation is `NOT_RUN` (a disposition) and blocks the cell; it
is never filled from a guess.

## 3. Feature-state enums

A cell declares each of the following; an undeclared value is a non-comparable
defect, not a default.

| Sub-field | Values | Declared default for the cells in this slice |
| --- | --- | --- |
| `speculation` | `none` / `sidecar:<row>` | `none`; no MTP or draft sidecar is paired (P0.1b) |
| `kv_type` | `default` / `f16` / `q8` / `q4` (as the artifact and path support) | `default`; no KV quant change without a new contract |
| `tier_policy` | `full-resident` / `tiered:<plan-ref>` | `full-resident` for the daily cell; a tiered policy needs the P3.2a resource plan |
| `read_ahead` | `on` / `off` | `off` except the beyond-memory paired cell |
| `batch` | integer | `1` |

## 4. Reject cases (tests this schema must survive)

- A manifest missing a **quality gate**, **baseline**, **minimum sample count** or
  **stop rule** is rejected.
- A manifest whose `context_tokens`, `page_state` or `feature_state` differs from
  the observed run is non-comparable.
- A manifest that sets a target after the first sample is invalid.
- A single sample is labelled `smoke`; it is not performance evidence.
- A `truncated-token-cap` stop is disqualified from decode-throughput posting and
  its quality claim is invalid.
- Cold/warm is accepted only from the recorded inspection output and threshold;
  otherwise the cell is `unknown` and excluded.
