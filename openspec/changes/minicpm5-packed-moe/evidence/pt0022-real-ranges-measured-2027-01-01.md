# PT-0022 Sec. 1.4 re-measured on the host that carries the pack (2027-01-01)

This record supports task Sec. 1.4 of `openspec/changes/minicpm5-packed-moe/tasks.md`
and requirement `minicpm5-packed-moe:minicpm5-packed-moe-02`, and nothing else.
It executes the two halves the earlier record could only state: the independent
stdlib reader against the pinned publisher file, and the engine's real-range
transform against the JSON that reader emits. It claims no device, served-graph,
speed or model-support result.

## Why this record exists

`evidence/pt0022-real-ranges.md` and the Sec. 1.3 record both carried Sec. 1.4 as
`NOT_RUN` with the blocker "the pinned 9.1 GB pack is not on the authoring host".
That blocker no longer stands on this host: the pinned file is present, so the
CPU-side steps were executed against it instead of restated.

## Pinned artifact identity ([measured] here)

- Repository: `openbmb/MiniCPM5-15B-A2.5B-GGUF` at commit
  `b88a7997e986940c7c55bb6f584ff73d2322ae66` (pin unchanged from PT-0022)
- File: `MiniCPM5-15B-A2.5B-Q4_K_M.gguf`
- Byte count: `9,115,883,936`
- SHA-256 (`sha256sum <artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf`):
  `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523` — equal to
  the pinned LFS digest, and re-measured a second time by the streaming
  `minicpm5_graph::verify_identity` in the `minicpm5_graph` run recorded beside
  this one.

## The independent reader re-run ([measured])

`scripts/minicpm5-layer-oracle.py`, stdlib only, no engine code, sha256
`083d413efb6e4d27d995cd0386c515e7a834292bfcb816714399ddd841da4c0d` (unchanged
from the PT-0022 pin):

```
python3 -B scripts/minicpm5-layer-oracle.py <artifact-dir>/MiniCPM5-15B-A2.5B-Q4_K_M.gguf 1 > <proof-dir>/oracle.json
```

Against the real pack it reports, and every value is identical to the PT-0022
record:

- `data_offset` `5,150,240`; eight layer-1 tensors; merged legal spans
  `437,327,392..672,086,176` and `672,094,368..767,056,032`
- selected experts `[76, 18, 46, 30, 86, 84, 97, 14, 153, 49, 20, 139, 47, 130, 155, 6]`
- normalized weights, first four `0.063161 0.063129 0.063127 0.062773`
- routed output, first six `-0.08003 -0.27748 -0.12966 0.41503 -0.09298 0.16177`
- largest router logit magnitude `7.1818` (inside the probe's declared +/-8)
- output digest `be14512b03f17dff6cac79c87fb118a8df35a18074951df1e63ad652de5fe7ac`

## The engine against that JSON ([measured])

`tests/minicpm5.rs::real_minicpm5_descriptors_and_layer_one_packed_moe_match_oracle`
decodes the eight layer-1 tensors through the engine's own table reader, refuses
`PackedMoe::bind(&index, 0)`, routes and reduces layer 1 through the `Cpu`
backend, and reads the pack only inside the oracle's merged spans through a
cover that rejects any read outside them.

Tolerance, declared before this run in `tests/minicpm5.rs` and in
`evidence/pt0022-real-ranges.md`: router logits and mixture weights
`2e-4 atol / 2e-4 rtol`; routed output `1e-3 atol / 1e-4 rtol`; expert ids exact.

Result: `1 passed`, and the measured line the test prints is

```
minicpm5 layer1 routed output max error 8.2328916e-7 largest 7.2300863e-1
```

so the routed transform is inside `8.24e-7` absolute on a largest value of
`7.23e-1` — four orders inside the declared atol. Ids, weights and the cold-cover
refusal all held in the same run.

## Command and revision ([measured])

```
NVDRIVER_SOURCE=<session-clone> RUSTILIO_MINICPM5_PROOF=<proof-dir> \
  python3 -B scripts/rebuild.py -- \
  cargo test --locked --features gguf --test minicpm5 -- --ignored --nocapture
```

executed at `0cfcf564455602ba071f9c49648b155b83cac304` in a clean detached
worktree of that commit. The wrapper's own lines for the run:

```
PASS nvdriver master 111ddbb30bcbd7c7b293b1a7d2cc492bf4fa788e up to date
PASS nvdriver master 111ddbb30bcbd7c7b293b1a7d2cc492bf4fa788e matches expected 111ddbb30bcbd7c7b293b1a7d2cc492bf4fa788e
PASS rebuild verified nvdriver 111ddbb30bcbd7c7b293b1a7d2cc492bf4fa788e rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
```

The pack is a full local copy, not a sparse carrier: the range discipline is
enforced by the test's cover, and a read outside the eight spans is refused
rather than served from a hole.

## Tests executed

- `tests/minicpm5.rs::real_minicpm5_descriptors_and_layer_one_packed_moe_match_oracle`
  — passed at `0cfcf564455602ba071f9c49648b155b83cac304` (CPU reference backend,
  real pinned pack, `--ignored`, 1.47 s)
- `scripts/minicpm5-layer-oracle.py <pack> 1` — the independent reader, rerun at
  the same revision; digest above

## GPU tests executed

- NOT_RUN. This requirement's CPU legs are the executed evidence; nothing here
  ran on a device. The device arm of the same question is Sec. 1.3's packed Q4_K
  path, still `NOT_RUN` with its owner, because `crates/rustilio-cuda` declares
  no Q4_K kernel. Owner: GPU lead, next same-cell window. No row in this record
  is a device, served-graph or speed claim.

## What this does not do

It binds one physical layer's routed transform against an independent reader. It
is not a session, tokenizer or model-level result; the model-level run is
recorded separately (Sec. 2.2/Sec. 3.2), and Sec. 2.3's independent graph reference and
Sec. 2.4's device reproduction remain open.
