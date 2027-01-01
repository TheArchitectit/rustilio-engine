# PT-0034 Sec. 3.2 full-graph greedy run on the pinned file (2027-01-01)

This record supports task Sec. 3.2 of `openspec/changes/minicpm5-packed-moe/tasks.md`
and requirement `minicpm5-packed-moe:minicpm5-packed-moe-04`: bind the pinned
publisher file as a full graph through every layer, run the pinned greedy input,
record the result, and make no speed claim. It is the same executed run recorded
under Sec. 2.2 in `evidence/pt0024-cpu-graph-measured-2027-01-01.md`; the per-layer
stored-type question Sec. 3.1 is unchanged and was re-run green in the Sec. 1.3 work.

## Bind ([measured])

Every block of the pinned `MiniCPM5-15B-A2.5B-Q4_K_M.gguf`
(`9,115,883,936` bytes,
sha256 `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`)
binds from a checked index, with each routed-expert down projection read at the
type the file stores for that layer. A cold cover refuses the bind, so no sparse
hole can be served as model data.

## Pinned greedy run ([measured])

Prompt `[0, 13, 902, 4242]`, 8 greedy tokens, twice:

```
minicpm5 greedy tokens [106, 130073, 130073, 130073, 130073, 130073, 130073, 130073] stop TokenLimit
minicpm5 first greedy id 106
```

Both runs produced the same stream, so the run is deterministic at this revision
and prompt; the teacher-forced logits over the full 130,560-wide vocabulary were
finite. Recorded as measured; no speed, fit or quality claim is made, and the
repeated id is reported as it is rather than smoothed over.

## Command and revision ([measured])

```
NVDRIVER_SOURCE=<session-clone> RUSTILIO_MINICPM5_PACK=<artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf \
  python3 -B scripts/rebuild.py -- \
  cargo test --release --locked --features gguf --test minicpm5_graph -- --ignored --nocapture
```

at `0cfcf564455602ba071f9c49648b155b83cac304`.

## Tests executed

- `tests/minicpm5_graph.rs::real_minicpm5_graph_greedy_is_deterministic_and_matches_reference`
  — passed at `0cfcf564455602ba071f9c49648b155b83cac304` (CPU backend, pinned
  pack, `--ignored`, `--release`)

## GPU tests executed

- NOT_RUN. The full-graph greedy run executed on the CPU reference backend only.
  The same graph on the stock device is Sec. 2.4, open with the lead as owner; no
  device claim is made from this record.

## What this does not do

It does not gate the stream against an independent implementation (Sec. 2.3, open),
it does not serve the graph (Sec. 2.4, open), and it does not report a speed.
