# The merged packed/device tip against the real pinned pack

Date: 2027-01-01. Requirements served: `minicpm5-packed-moe-01`,
`minicpm5-packed-moe-02` (tasks 1.4), `minicpm5-packed-moe-03` (tasks 2.2, 2.3)
and `minicpm5-packed-moe-04` (task 3.2).

Code under test: `work/2027-01-01-minicpm5-device-adapter` tip
`8a94a57d50f8dad5aac19d7fabb706ba2af07024`, the merge of
`origin/work/2027-01-01-pt0020-q4k-kernel` (`6ca4533e`) into the PT-0022
arithmetic-class slice. This record is documentation only; the suite below ran
at that code SHA.

Every claim is labelled: **[measured]** executed on this host in the run named,
**[inspected]** read from a file in the tree at this commit, **[unverified]**
asserted and not executed.

## The pack is present, and it is the pin

The device-lane record (`pt0020-device-lane.md`, blocker 1) reported the pinned
pack absent: it saw a 2,791,874,560-byte GGUF probe and refused before reading.
That blocker does not hold on this host. [measured]

```text
path   /mnt/data/[user-01]/tmp/opencode/models/minicpm5-15b-a2.5b/MiniCPM5-15B-A2.5B-Q4_K_M.gguf
bytes  9,115,883,936
sha256 658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523
```

Both values are the pin the graph declares (`PACK_BYTES`, `PACK_SHA256`,
repository `openbmb/MiniCPM5-15B-A2.5B-GGUF` at
`b88a7997e986940c7c55bb6f584ff73d2322ae66`). [measured] `sha256sum` over the
whole 9.1 GB file; the engine's own `Identity::measure` printed the same pair
inside the graph run below and `require_pinned` accepted it.

## Task 1.4 — cumulative import and local regressions on the real ranges

Independent reference: `scripts/minicpm5-layer-oracle.py`, stdlib only, its own
GGUF reader and its own Q4_K/Q6_K/F32 decoders. [measured] it ran on this host
in 9.9 s and emitted `oracle.json` for layer 1; the selected expert ids it
reports are
`[76, 18, 46, 30, 86, 84, 97, 14, 153, 49, 20, 139, 47, 130, 155, 6]`, the same
16 ids the 2026-12-29 record holds.

The proof directory carries a sparse `range-backed.gguf` (header plus the two
layer-1 spans, 334,870,688 bytes copied into a 9,115,883,936-byte logical
file), so a read outside a pinned range is a read of a hole the cover refuses.

```text
RUSTILIO_MINICPM5_PROOF=<proof-dir> cargo test --release --locked --features gguf \
  --test minicpm5 -- --ignored --nocapture \
  real_minicpm5_descriptors_and_layer_one_packed_moe_match_oracle

minicpm5 layer1 routed output max error 8.2328916e-7 largest 7.2300863e-1
test result: ok. 1 passed; 0 failed; 0 ignored
```

[measured] `minicpm5-packed-moe-01`: every probed descriptor (shape, kind,
offset, extent) and the data offset match the independent reader, against the
real 418-tensor table. `minicpm5-packed-moe-02`: 16/16 ids identical, mixture
weights and router logits inside the declared `2e-4/2e-4`, the 2048-wide routed
output at `8.2328916e-7` against a largest magnitude of `7.2300863e-1`
(declared `1e-3` atol / `1e-4` rtol), and a cover with no ranges refuses the
payload in the same test.

## Task 2.2 — the CPU graph binds and generates deterministically

```text
RUSTILIO_MINICPM5_PACK=<pack> cargo test --release --locked --features gguf \
  --test minicpm5_graph -- --ignored --nocapture \
  real_minicpm5_graph_greedy_is_deterministic_and_matches_reference

minicpm5 identity Identity { bytes: 9115883936, sha256: "658e…f523" }
minicpm5 greedy tokens [106, 130073, 130073, 130073, 130073, 130073, 130073, 130073] stop TokenLimit
minicpm5 first greedy id 106
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out
```

[measured] all 28 blocks bind on the CPU backend through the range-backed
reader, the greedy stream is identical across two runs of the same prepared
graph, teacher-forced logits are exactly `VOCAB = 130560` finite values, and a
reader with an empty cover refuses to bind. The run's own timing rows
(`prefill_ms=27135 total_ms=57536` and `prefill_ms=17075 total_ms=44024`) are
printed by the engine, **not** a speed claim: one CPU host, two runs, no
comparison.

## Task 2.3 — NOT_RUN, and the owner is named

The reference leg of the same test prints
`minicpm5 graph reference NOT_RUN: no RUSTILIO_MINICPM5_GRAPH_REFERENCE`, and no
independent MiniCPM5 implementation exists on this host (the in-tree llama.cpp
has no `minicpm5_moe` graph). Task 2.3 stays `NOT_RUN` with the open GAP already
recorded in `pt0024-served-graph.md` — owner the lead, expiry 2027-01-12. The
token stream above is this engine's own output, so it is a determinism and
finiteness row and nothing more.

## Task 3.2 — the full graph at each layer's stored type

The pack's routed experts are not one type per projection. [measured] from the
real tensor table:

| Projection | Stored types over the 27 routed layers |
| --- | --- |
| `ffn_gate_exps.weight` | Q4_K × 27 |
| `ffn_up_exps.weight` | Q4_K × 27 |
| `ffn_down_exps.weight` | Q4_K × 14, Q6_K × 13 |

So a full-graph bind must accept both down types layer by layer rather than
assuming one; the layer-1 oracle leg above runs the Q6_K down arm and the
device-grid oracle covers both (layer 1 down is Q6_K, layer 27 down is Q4_K).
[measured] the graph run in task 2.2 binds all 28 blocks of this pack and
generates the pinned 4-id prompt; task 3.2's "record the result and no speed
claim" is that row.

## The device row stays NOT_RUN, on the cell alone

LQ-026 (`cuda-device-minicpm5`) is unchanged: the sanctioned cell is bare metal
on the approved one-GPU Ada node, which this session cannot reach, and this
workstation is not a run target (two display-active, shared cards; the host
cannot clear the free-memory floor). Neither card is used here and no result
from another cell cross-credits the row. `GPU tests executed:` none.

The pinned pack half of that blocker is now closed by the measurement above; the
cell half is not, so the row is still `NOT_RUN` and the partition is not
accepted on this record.

## What this does not claim

No model-level support, no served-server row, no throughput or quality figure,
no device qualification and no cross-cell credit. `PackedMoe::bind` still
refuses the dense layer 0, and the only operator the device kernel's arithmetic
is proven against here is the host scalar reference and the stdlib oracle at the
one layer those legs cover.

## The gate rows at the merged tip

Run from this checkout with `NVDRIVER_SOURCE` on a per-session clone, live
identities refreshed before and after [measured]:

```text
cargo fmt --all -- --check                                  PASS
cargo test --locked                                         PASS
cargo test --locked --all-features                          PASS
cargo clippy --locked --all-targets --all-features -- -D warnings PASS
cargo build --locked --release --all-features               PASS
run cpu bigram / residual / contextual                      PASS
scripts/run-aiggp-gates.sh                                  22 OK, 7 FAIL, 2 NOT_RUN elsewhere; every failure the merge could touch is fixed
```

Three gate findings the merge had to fix, all in files this merge brought in:
the Q4_K block-count doc linked a free function that does not exist, the two
device-lane scripts were absent from `CHECKSUMS.sha256`, and the device oracle
carried no exec bit. `openspec validate --strict` also refused the change
because tasks 18.1-18.3 sat under group 4; they are 4.1-4.3 now.

The gates still failing at this tip are not this change's and were reproduced on
`origin/main` (`99ad0efb`) before being reported: `charset`
(`openspec/changes/product-loopback/evidence/p21b/02-suite.txt`), `secret-scan`
(the same change's `contracts/pack-M-13.json`), `manifest-join`
(`test_text_contract`, `test_transport_contract` declared and unwired),
`proof-gate` (235 hard failures on main), `spec-index` (drift on main),
`completion-audit` (235-249 missing verifications on main) and `semantic-scan`,
which is a tooling error on this host (no TypeScript compiler API) and evaluated
nothing. `spec-state` and `topology-hygiene` are `NOT_RUN` on main too.
`scripts/check-pushed.py` is `NOT_RUN` in this shared checkout: six work
branches of other lanes sit unpushed here, so the repo-wide gate refuses before
the test block.
