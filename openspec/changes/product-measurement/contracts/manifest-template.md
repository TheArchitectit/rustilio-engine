# P3.1a - pre-run run-manifest template

**Status:** P3.1a working record; documentation only. This is a **template**, not a
filled manifest and not a result. Copy it for each cell **before** the first
sample. A manifest filled after the first sample is non-comparable. `NOT_RUN` is a
disposition, never an evidence class.
**Binds:** [`measurement-contract.md`](measurement-contract.md) and
[`cell-key-schema.md`](cell-key-schema.md).

## 1. How to use

1. Copy the block in Sec. 2 to a new dated record named for the cell.
2. Fill every field before the first sample. If a value cannot be observed,
   write `BLOCKED: <named input>` or `unverified`; never guess and never leave it
   blank.
3. Record the page-cache drop method and the pre-sample inspection output before
   the first sample (Sec. 3).
4. Run. Append the raw samples (Sec. 4) without editing the header.
5. Reject the whole record if any field was edited after the first sample.

## 2. Manifest header (fill before the run)

```text
cell_id:                 <e.g. Q4-8K-COLD>
declared_at:             <ISO-8601 UTC>
declared_by_role:        benchmark writer (role)

# --- cell key (cell-key-schema.md) ---
model_row:               M-__
model_identity:          <manifest row tuple reference; shard set lists every shard>
quant_label:             <general.file_type + filename label>
quant_layout_state:      unverified            # P1.1 owns tensor-level verification
graph_family:            <declared graph family>
context_tokens:          <4096 | 8192 | 32768>
slot_batch:              single
feature_state:
  speculation:           none
  kv_type:               default
  tier_policy:           full-resident
  read_ahead:            off
  batch:                 1
backend_device_class:    <cpu-oracle | gpu-16gib-ada-product | gpu-pascal-research>
page_state:              <cold | warm | unknown>
build_hash:              <full commit SHA + dirty:false|true>
input_hash:              <SHA-256 over materialized fixtures and rendered prompts>

# --- declared before data ---
baseline_ref:            <same-cell measured record | reproduced upstream: <source>>
target:                  <ratified H-DD value | contract value | BLOCKED: architect input>
min_samples:             BLOCKED: architect input (see evidence-governance-addenda)
percentiles:             median(p50), p10, p95          # nearest-rank p10/p95
stop_rule:               eos | stop-sequence | truncated-token-cap | cancelled | timeout | error
quality_gate:            <WC-01 | WC-02 | WC-03 | WC-04>
quality_reference:       <independent same-artifact reference | NOT_RUN: no reference>
```

The `min_samples` line is the only place the floor is declared; a value added
after a result is invalid. `H-DD-04` names `>= 20` for its p10 feasibility check
only.

## 3. Page-cache block (fill before the first sample)

```text
backing_files:           <every physical file for the row; shard set lists all shards>
drop_method:             <mechanism + exact parameters applied for a cold run>
inspection_tool:         <tool and revision; repo-relative invocation>
inspection_at:           <ISO-8601 UTC, immediately before the first sample>
inspection_output:
  <backing file 1>:      resident_bytes=<n> of total_bytes=<n>  (resident_ratio=<r>)
  <backing file 2>:      ...
resident_page_threshold:
  cold_accept:           resident_bytes <= 1% of total backing-file bytes
  warm_accept:           resident_bytes >= 90% of total backing-file bytes
page_state_resolved:     <cold | warm | unknown>   # only from the output above
```

If `drop_method`, `inspection_output` or `resident_page_threshold` is missing, or
the output does not match the claimed state, set `page_state_resolved: unknown`
and exclude the cell from cold/warm claims. A warm repeat is the same prompt with
no intervening drop.

## 4. Raw sample record (append after the run, header unchanged)

| # | prompt_tokens P | generated_tokens N (actual) | t_send | t_first | t_last | prefill_s | ttft_ms | decode_tok_s | stop_reason | quality_outcome |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | | | | | | | | | | |
| 2 | | | | | | | | | | |

- `N` is the actual generated count, never the requested cap.
- `decode_tok_s = (N - 1) / (t_last - t_first)`, defined only for `N >= 2`.
- `prefill_s` is recorded only if the engine exposes a distinct prompt-processing
  interval; otherwise `NOT_APPLICABLE` (never substitute TTFT).
- A `truncated-token-cap` stop is kept in the raw record but is **excluded** from
  every decode percentile, median, target and claim, and its quality outcome is
  `invalid`.
- Scores for `S-6` (6/6), `T-20` (20/20) and logits are recorded in a separate
  quality block, never beside the speed figures.

## 5. Pre-run reject checklist (a manifest fails if any is "no")

- [ ] Cell key fields 1-17 all present (or explicitly `BLOCKED`/`unverified`).
- [ ] A quality gate is named, with reference availability.
- [ ] A baseline is named (same-cell or `reproduced upstream`).
- [ ] A minimum sample count is declared (integer or `BLOCKED: architect input`).
- [ ] A stop rule is declared.
- [ ] The target is declared before any data; no target added later.
- [ ] The page-cache drop method, inspection output and threshold are recorded.
- [ ] No host, username, private path, serial or topology detail appears; the
      cell class and `O-REV-9` are the environment identity.

A manifest that fails any box is not a valid pre-run manifest and its result is
non-comparable.
