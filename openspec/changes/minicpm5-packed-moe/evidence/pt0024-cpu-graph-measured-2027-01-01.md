# PT-0024 Sec. 2.2 measured on the host that carries the pack (2027-01-01)

This record supports tasks Sec. 2.2, Sec. 2.3 and Sec. 2.4 of
`openspec/changes/minicpm5-packed-moe/tasks.md` and requirement
`minicpm5-packed-moe:minicpm5-packed-moe-03`. Sec. 2.2 is executed here on the CPU
backend against the pinned publisher file. Sec. 2.3 and Sec. 2.4 stay `NOT_RUN`, each for
a reason measured or inspected below, never for "the pack is missing".

## Artifact and graph ([measured])

The pinned file is present on this host and its SHA-256 is the pin:

- `MiniCPM5-15B-A2.5B-Q4_K_M.gguf`, `9,115,883,936` bytes,
  sha256 `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`
- measured twice here: once with `sha256sum`, once by the graph's own streaming
  `verify_identity`, which prints
  `Identity { bytes: 9115883936, sha256: "658e7b69…cf523" }` before any tensor is
  read; a mismatch would have refused the bind.

`tests/minicpm5_graph.rs::real_minicpm5_graph_greedy_is_deterministic_and_matches_reference`
then bound all 28 blocks from a checked `Index`, read every tensor through a
range-backed cover (a read outside a declared tensor range is refused, and a cold
cover with no ranges must refuse to bind), and ran the pinned token-id prompt
`[0, 13, 902, 4242]` twice.

Measured stream, identical in both runs:

```
minicpm5 greedy tokens [106, 130073, 130073, 130073, 130073, 130073, 130073, 130073] stop TokenLimit
minicpm5 first greedy id 106
```

Teacher-forced logits at the final prompt position were 130,560 wide and every
value finite (asserted in the test). The run reported `prefill_tokens=4`,
`generated_tokens=8` and two `inference:` lines; no latency is claimed here and
none is a throughput statement — the build was `--release` only so the run would
finish inside the window.

## Sec. 2.3 — NOT_RUN, and why

Sec. 2.3 requires the token stream, stops and teacher-forced logits to be gated
against an *independent* MiniCPM5 reference within the tolerance declared before
the run (`evidence/pt0024-served-graph.md`: token equality, `atol 1e-2`,
`rtol 1e-3`). No such reference exists on this host, and this is inspected, not
assumed:

- `scripts/minicpm5-layer-oracle.py` is a one-layer routed-transform reader; it
  has no attention, RoPE, norm, head or kv-cache path, so it cannot produce a
  token stream.
- The vendored tree carries `gemm` and `tokenizers` only; `candle` is compiled
  from the registry and has no `minicpm5_moe` architecture, and the in-tree
  llama.cpp has no such graph either — the gap row in
  `evidence/pt0024-served-graph.md` still stands.

Writing a second full-graph implementation here would not close this: the
engine's gated-attention element order and RoPE convention are recorded as
`inferred`, and an oracle authored from the same inference would reproduce the
inference and test only arithmetic. Owner: lead. Resolution criteria: a graph
reference produced by an implementation this tree did not author, for the pinned
prompt, compared with the tolerances above. The measured stream above is the
value that reference has to meet, so the comparison needs no engine re-run.

## Sec. 2.4 — NOT_RUN, and why

The CPU graph is prepared here; the device leg is not. It needs the stock Ada
cell in the supervised model-workload window (`docs/GPU-TEST-PROCEDURE.md`), and
this session has no cell address or alias to target: there is no `ssh` config or
in-tree inventory naming it, and the known-hosts entries are unlabelled
addresses. This is a missing access method in this session, not a claim that the
cell is unreachable. Owner: lead, in the next supervised window. Resolution
criteria: the same test prepared with the device backend reproducing the token
stream, the stop and the teacher-forced logits above, plus the fit/usable-context
capture the PT-0024 note already specifies.

## Command and revision ([measured])

```
NVDRIVER_SOURCE=<session-clone> RUSTILIO_MINICPM5_PACK=<artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf \
  python3 -B scripts/rebuild.py -- \
  cargo test --release --locked --features gguf --test minicpm5_graph -- --ignored --nocapture
```

at `0cfcf564455602ba071f9c49648b155b83cac304`, in a clean detached worktree of
that commit, with the wrapper re-verifying both identities around the run:

```
PASS nvdriver master a6fa379708d2fb0b9a3ea2496ba92b6c8230bd38 advanced from f8977855ff70fa24766f7765a3cab0c0158d5422
PASS nvdriver master a6fa379708d2fb0b9a3ea2496ba92b6c8230bd38 matches expected a6fa379708d2fb0b9a3ea2496ba92b6c8230bd38
PASS rebuild verified nvdriver a6fa379708d2fb0b9a3ea2496ba92b6c8230bd38 rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
```

## Tests executed

- `tests/minicpm5_graph.rs::real_minicpm5_graph_greedy_is_deterministic_and_matches_reference`
  — passed at `0cfcf564455602ba071f9c49648b155b83cac304` with the pinned pack
  (`--ignored`, `--release`, CPU backend). The reference half of the test is the
  arm that stayed unrun: the test prints
  `minicpm5 graph reference NOT_RUN: no RUSTILIO_MINICPM5_GRAPH_REFERENCE`.

## GPU tests executed

- NOT_RUN. No device was selected, prepared or run from this record. Owner: lead,
  supervised model-workload window; blocker and resolution criteria are in Sec. 2.4
  above.

## What this does not do

No throughput, quality, fit or support claim; `generated_tokens=8` with a
repeated id is a determinism and finiteness result at one pinned prompt, not a
statement about the model's output quality.
