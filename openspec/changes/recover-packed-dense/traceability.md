# Traceability — dense-slice-replay (proposed)

Source review only: this package ran no tests, builds, probes or model work. Paths below are the recovered PR #2 tree, not files added to main.

| Field | Value |
| --- | --- |
| PR #2 ref / exact SHA | `refs/pull/2/head` / `5ae33acae0270b97c8da6d4e6f441541a709b685` (`work/queue-wave2`, targets the driver branch) |
| PR #1 ref / exact SHA | `refs/pull/1/head` / `3614cc4b973120b9315d75fd5e964e48d39eb78e` (other scope; not recovered here) |
| Merged main reviewed | `461c9ca` (includes `research/alternate-driver-support`) |
| Pinned GGML reference | `llama.cpp` `b10488-11-g1deefcca3` (`ggml-common.h`, `ggml-quants.c`) |

| Requirement (exact heading) | Source path | Test reference | Linked P phase | Gate gap |
| --- | --- | --- | --- | --- |
| Packed codec rows match pinned geometry and reference bits | `src/quant_codecs.rs`, `src/gguf.rs` | `tests/q2_0_decoder.rs`, `tests/quant_codecs.rs`, `tests/gguf.rs` | P4.1b | `Q2_0` is the tag PR #2 adds; `Q4_K`, `Q5_K` and `Q6_K` were already index-accepted, so no K-tag rejection is implied. Exact declared row length is required, including overlong rows with extra whole blocks |
| IQ and K-quant replay preserves tables and scales | `src/quant_codecs.rs` | `tests/quant_codecs.rs`, `tests/iq2_xs_decoder.rs`, `tests/iq1_s_decoder.rs`, `tests/iq1_m_decoder.rs`, `tests/q4_k_row_proof.rs` | P4.1b | Reference bits cover the exercised blocks only; no target pack is decoded |
| A shard set is closed or refused | `src/shard_manifest.rs` | `tests/shard_manifest.rs` | P1.1, P4.1a | FNV-1a 64 is integrity, never product identity; no decode wired into a bound plan |
| Dense FFN replay separates exact and order-dependent halves | `src/ffn_shard.rs` | `tests/ffn_row_shard.rs` | P4.1b | Synthetic only; `5e-6` down and `1e-5` full-FFN relative L2 are historical synthetic-only bounds, not a product tolerance; real layer-0 slice `NOT_RUN` |
| Text, head and ring boundaries fail closed | `src/dense_text.rs`, `src/async_ring.rs` | `tests/dense_text.rs`, `tests/async_ring.rs` | P2, P4.2a, P4.2b | No tokenizer artifact, end id or context length established; the head binds exactly `[vocab, hidden]` weights, takes one finite hidden vector and must return exactly `vocab` finite logits; the ring has no pinning, async copy, threading or timing |
| Real-data gate (not a requirement) | `tests/support/dense_slice.rs`, `tests/dense_ffn_slice.rs`, `scripts/check-dense-ffn-slice.sh` | opt-in `#[ignore]` test | P4.1b | Needs owner-supplied exact ranges, pack length, per-range SHA-256, activation and an external oracle; never reports PASS without them |

Lint state: the only recorded Clippy hit is `src/quant_codecs.rs:135` on historical head `46a2fa9`. Seven further `chunks_exact` sites were identified by static reading, not by a Clippy run at the pinned snapshot. No waiver is recorded.

Artifact note: historical metadata in `docs/research/dense-targets.md`, including any pack length or full-file digest it lists, is not the owner-supplied range manifest and is not a pinned requirement here; it must not be presumed to match an owned variant. The 27B target is unconfirmed, so no 27B target or pack size is pinned. Any future real run must record the exact pack length and per-range SHA-256 supplied by the owner. SHA-256, not FNV, is the product identity.
