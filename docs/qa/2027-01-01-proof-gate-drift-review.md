# Proof-ledger drift review (2027-01-01)

[measured, command `python3 .devgate/scripts/openspec_proof_gate.py --root .
--check --report`, and a per-file recorded-vs-current sha256 diff of
`.guardrails/openspec-proof-ledger.json` against the working tree; branch
`work/2027-01-01-ci-gate-debt-batch1`] The proof gate refuses a rebuild before
the drift is reviewed: 96 requirements' bound files no longer match their
recorded digests. This note is that review. Every drift below is a landed
change to a bound file after the ledger's last build; none of them is a
digest forgery, and no recorded binding is being re-pointed to a file that
does not implement its requirement. The rebuild re-stamps digests at this
head and changes no binding's file set.

## Drift classes (43 files)

1. **Engine crate split** (`Split the engine into base, GGUF, CUDA and
   fixtures crates` and follow-ups): `src/lib.rs`, `src/cuda.rs`,
   `src/cuda/pipeline.rs`, `src/cuda/tests.rs`, `src/gguf.rs`,
   `src/graph_state/capability.rs`, `src/pipeline.rs`, `src/packed_decoder.rs`,
   `src/packed_operators.rs`, `src/inkling2_tokenizer.rs` and the moved
   module content. The markers moved with their code; the requirements they
   bind are unchanged.
2. **Partition stage re-cuts** (the PT-0029/0031/0032 re-cuts onto registered
   partition bases): `src/chat_template.rs`, `src/local_chat_api/*`,
   `src/minicpm5*.rs`, `src/qwen36_generate.rs`, `tests/*`. Same work,
   re-anchored commits; content drift is review comments and re-exports.
3. **Gate and release tooling evolution** (`scripts/check-release.py`,
   `scripts/check-local.sh`, `.github/workflows/gates.yml`,
   `tests/test_release.py`): the release-cadence and push-gate rules these
   files enforce grew new checks (arrival-in-ancestry, first-parent tag
   reading, README release-history limits). The alpha-release-discipline
   bindings they carry point at the same enforcing code.
4. **Served-measurement and device-lane work** (`src/local_chat_api/served.rs`
   area files, `src/packed_generate.rs`, `src/qwen35_head.rs`,
   `tests/prefill_*`, `tests/calibration_parity.rs`): the PT-004x/PT-0050
   landed work.
5. **The CI gate-debt batch itself** (this branch): the charset pass replaced
   denied glyphs in bound files (`src/metrics.rs`, `src/cuda.rs`,
   `src/local_chat_api/served.rs`, `tests/residency_route.rs` and others) and
   the topology scrub changed one probe line in `src/local_chat_api/
   exposure_scope.rs`. These are exactly the changes named in
   `docs/qa/2027-01-01-ci-gate-debt-batch1.md` and
   `docs/qa/2027-01-01-topology-history-scrub.md`.

## Verdict

The drift is legitimate line-of-work change, reviewed file by file above.
No binding is widened, no hash is invented. The rebuild below re-stamps the
recorded digests to the bytes at this head; requirements whose implementation
carries no marker stay unproven and are wired separately or left open with
reasons, never re-stamped into green.

## Composition of the 96 entries, re-measured

A second pass over the same 96 entries, resolving each requirement's recorded
sources against the live marker scan, splits the count two further ways:

| shape | count | what differs from the recorded binding |
| --- | --- | --- |
| same paths, same marker lines, new bytes | 50 | the bound file was edited; the marker did not move |
| binding file set or marker lines changed | 43 | the implementation moved (crate split) or a marker was gained |
| marker line moved and bytes changed | 3 | `alpha-rel-03`, `drv-sel-03`, `chat-api-02` |

53 distinct commits in `6d43a93c..HEAD` touch a bound file. No requirement lost
a binding in the window: every hash-drift entry still resolves to a file that
exists at this head. Two entries
(`device-parity-window-2026-12-26-01`, `product-accelerator-06`) were recorded
with an EMPTY source list and now carry real markers in
`scripts/run-gpu-tests.sh`, `scripts/run-gpu-workload.sh`,
`src/local_chat_api/device.rs`, `src/local_chat_api/qwen36.rs` and
`tests/device_selection.rs`: that drift is a binding gained, not lost.

### Appendix: every drifted requirement, its shape and the commits touching it

| requirement | shape | files re-bound / re-hashed | commits since the ledger build |
| --- | --- | --- | --- |
| accelerated-inference/product-accelerator-18 | binding-changed | `src/local_chat_api/served.rs`, `src/packed_generate.rs`, `src/qwen35_head.rs`, `tests/prefill_batched_parity.rs`, `tests/prefill_scaling.rs` | acb81e4d, 398ccf86, f96cb635, df3f0315, 7de12ed9, 9e736f9c, 5cd2343d, 4e9c3f69, c03c0770, bd62b1ea, 391dc00a, 44216c17, 29cb6f92, 3ac60e12, f585b44c, ca5ee6d5, 6c4d9027 |
| alpha-releases/alpha-rel-03 | binding-changed | `tests/test_release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| artifact-lifecycle/product-core-02 | binding-changed | `crates/rustilio-gguf/src/artifact/gguf.rs`, `crates/rustilio-gguf/src/artifact/mod.rs`, `src/artifact/gguf.rs`, `src/artifact/mod.rs`, `tests/artifact_lifecycle.rs` | d81d8f5e |
| artifact-lifecycle/product-core-03 | binding-changed | `crates/rustilio-gguf/src/artifact/gguf.rs`, `crates/rustilio-gguf/src/artifact/mod.rs`, `crates/rustilio-gguf/src/artifact/native.rs`, `src/artifact/gguf.rs`, `src/artifact/mod.rs`, `src/artifact/native.rs`, `tests/artifact_lifecycle.rs`, `tests/artifact_strata_adapter.rs` | d81d8f5e |
| artifact-lifecycle/product-core-04 | binding-changed | `crates/rustilio-gguf/src/artifact/gguf.rs`, `crates/rustilio-gguf/src/artifact/mod.rs`, `crates/rustilio-gguf/src/artifact/native.rs`, `src/artifact/gguf.rs`, `src/artifact/mod.rs`, `src/artifact/native.rs`, `tests/artifact_lifecycle.rs`, `tests/artifact_strata_adapter.rs` | d81d8f5e |
| artifact-lifecycle/product-core-05 | binding-changed | `crates/rustilio-gguf/src/artifact/mod.rs`, `src/artifact/mod.rs`, `tests/artifact_lifecycle.rs` | d81d8f5e |
| cuda-driver-selection/cuda-loader-interposer-bound-01 | binding-changed | `crates/rustilio-cuda/src/cuda_soname.rs`, `src/cuda_soname.rs` | d81d8f5e |
| cuda-driver-selection/cuda-loader-interposer-bound-02 | binding-changed | `crates/rustilio-cuda/src/cuda_soname.rs`, `src/cuda_soname.rs` | d81d8f5e |
| cuda-driver-selection/drv-sel-01 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/driver.rs`, `crates/rustilio-cuda/src/driver/probe.rs`, `src/cuda.rs`, `src/driver.rs`, `src/driver/probe.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| cuda-driver-selection/drv-sel-02 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/driver.rs`, `src/cuda.rs`, `src/driver.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| cuda-driver-selection/drv-sel-03 | binding-changed | `src/main.rs`, `tests/cli.rs` | c3dcf48e, d6ec3d3a, 398ccf86 |
| cuda-driver-selection/drv-sel-04 | binding-changed | `crates/rustilio-cuda/src/driver.rs`, `crates/rustilio-cuda/src/driver/probe.rs`, `src/driver.rs`, `src/driver/probe.rs` | d81d8f5e |
| cuda-driver-selection/drv-sel-05 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `src/cuda.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| cuda-driver-selection/drv-sel-06 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/driver.rs`, `crates/rustilio-cuda/src/driver/probe.rs`, `src/cuda.rs`, `src/driver.rs`, `src/driver/probe.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| cuda-driver-selection/drv-sel-07 | binding-changed | `crates/rustilio-cuda/src/cuda_soname.rs`, `crates/rustilio-cuda/src/cuda_soname_tests.rs`, `src/cuda_soname.rs`, `src/cuda_soname_tests.rs` | d81d8f5e |
| device-qualification/device-parity-window-2026-12-26-01 | binding-changed | `scripts/run-gpu-tests.sh`, `scripts/run-gpu-workload.sh` | e371f9e2, 5a308ed7, 729a740b |
| device-qualification/product-accelerator-06 | binding-changed | `scripts/run-gpu-tests.sh`, `scripts/run-gpu-workload.sh`, `src/local_chat_api/device.rs`, `src/local_chat_api/qwen36.rs`, `tests/device_selection.rs` | e35f2732, 938aa2e7, 90811d2a, d6ec3d3a, e371f9e2, 5a308ed7, 729a740b |
| driver-offline-preflight/drv-pf-01 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight_ordering.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-02 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-03 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs`, `tests/preflight_bin_test.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-04 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs`, `tests/preflight_bin_test.rs`, `tests/preflight_error_boundary.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-05 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/driver.rs`, `tests/preflight.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-06 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs`, `tests/preflight_error_boundary.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-07 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs`, `tests/preflight_bin_test.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-08 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-09 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-10 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs`, `tests/preflight_error_boundary.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-11 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs`, `tests/preflight.rs` | d81d8f5e |
| driver-offline-preflight/drv-pf-12 | binding-changed | `crates/rustilio-cuda/src/driver/preflight.rs`, `src/driver/preflight.rs` | d81d8f5e |
| inkling2-packed-moe/inkling2-packed-moe-01 | binding-changed | `crates/rustilio-gguf/src/gguf.rs`, `src/gguf.rs` | d790d687, d080be4a, 1e63a13f, a2278a2a, d81d8f5e, 3ac60e12 |
| inkling2-raw-tokenizer/inkling2-raw-tokenizer-01 | binding-changed | `crates/rustilio-gguf/src/inkling2_tokenizer.rs`, `src/inkling2_tokenizer.rs` | d81d8f5e |
| inkling2-raw-tokenizer/inkling2-raw-tokenizer-02 | binding-changed | `crates/rustilio-gguf/src/inkling2_tokenizer.rs`, `src/inkling2_tokenizer.rs` | d81d8f5e |
| inkling2-raw-tokenizer/inkling2-raw-tokenizer-03 | binding-changed | `crates/rustilio-gguf/src/inkling2_tokenizer.rs`, `src/inkling2_tokenizer.rs` | d81d8f5e |
| local-chat-api/chat-api-02 | binding-changed | `tests/local_chat_api.rs` | 3ac60e12 |
| local-chat-api/qwen36-local-chat-api-04 | binding-changed | `src/local_chat_api.rs`, `src/local_chat_api/models.rs`, `src/local_chat_api/qwen36.rs`, `tests/local_chat_api_models.rs` | 938aa2e7, d6ec3d3a, 398ccf86, f96cb635, 4e9c3f69, bd62b1ea, 5c14b29e, 29cb6f92, 34161c0d, 3ac60e12, f585b44c |
| minicpm5-packed-moe/minicpm5-packed-moe-03 | binding-changed | `scripts/check-minicpm5-device.sh`, `src/local_chat_api/device.rs`, `src/local_chat_api/minicpm5.rs`, `src/minicpm5_chat.rs`, `src/minicpm5_device.rs`, `src/minicpm5_graph.rs`, `src/minicpm5_identity.rs`, `tests/device_selection.rs` | e35f2732, 938aa2e7, 90811d2a, d6ec3d3a, 1e63a13f, 6f7260f8, 646be440, 0e6522cf, 398ccf86, f96cb635, 4e9c3f69, bd62b1ea, 5c14b29e, 29cb6f92, 3ac60e12 |
| nvrtc-generation-selection/nvrtc-sel-01 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/nvrtc_compat/mod.rs`, `crates/rustilio-cuda/src/nvrtc_compat/pin_policy_tests.rs`, `src/cuda.rs`, `src/nvrtc_compat/mod.rs`, `src/nvrtc_compat/pin_policy_tests.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| nvrtc-generation-selection/nvrtc-sel-02 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/nvrtc_compat/discovery.rs`, `crates/rustilio-cuda/src/nvrtc_compat/mod.rs`, `crates/rustilio-cuda/src/nvrtc_compat/pin_policy_tests.rs`, `src/cuda.rs`, `src/nvrtc_compat/discovery.rs`, `src/nvrtc_compat/mod.rs`, `src/nvrtc_compat/pin_policy_tests.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| nvrtc-generation-selection/nvrtc-sel-03 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/cuda/tests.rs`, `src/cuda.rs`, `src/cuda/tests.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c, ca5ee6d5 |
| nvrtc-generation-selection/nvrtc-sel-04 | binding-changed | `crates/rustilio-cuda/src/cuda.rs`, `crates/rustilio-cuda/src/nvrtc_compat/discovery.rs`, `crates/rustilio-cuda/src/nvrtc_compat/mod.rs`, `src/cuda.rs`, `src/nvrtc_compat/discovery.rs`, `src/nvrtc_compat/mod.rs` | acb81e4d, 1e63a13f, 9e29c362, d81d8f5e, 3ac60e12, f585b44c |
| packed-operators/product-efficiency-01 | binding-changed | `crates/rustilio-gguf/src/artifact/gguf/packed.rs`, `src/artifact/gguf/packed.rs`, `tests/packed_descriptors.rs` | d81d8f5e |
| qwen36-gguf-probe/qwen36-gguf-foundation-01 | binding-changed | `crates/rustilio-gguf/src/gguf.rs`, `src/gguf.rs` | d790d687, d080be4a, 1e63a13f, a2278a2a, d81d8f5e, 3ac60e12 |
| residency-policy/product-efficiency-04 | binding-changed | `src/residency/mod.rs`, `src/residency/reader.rs`, `tests/placement_plan_bytes.rs` | acb81e4d, d080be4a, 6c4272a6, 391dc00a, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| resident-fp32-pipeline/session-resident-activations-01 | binding-changed | `crates/rustilio-base/src/pipeline.rs`, `src/pipeline.rs` | d81d8f5e |
| resident-fp32-pipeline/session-resident-activations-02 | binding-changed | `crates/rustilio-cuda/src/cuda/pipeline.rs`, `src/cuda/pipeline.rs` | d81d8f5e, 3ac60e12 |
| resident-fp32-pipeline/session-resident-activations-03 | binding-changed | `crates/rustilio-fixtures/src/fixtures.rs`, `src/fixtures.rs` | d81d8f5e |
| accelerated-inference/product-accelerator-02 | sha-only | `tests/calibration_parity.rs` | 6c411727, e371f9e2, ca5ee6d5 |
| accelerated-inference/product-accelerator-10 | sha-only | `tests/calibration_parity.rs` | 6c411727, e371f9e2, ca5ee6d5 |
| aiggp-gate-wiring/gate-wire-01 | sha-only | `.github/workflows/gates.yml` | 831e8cde, bdc1e99d |
| alpha-releases/alpha-release-discipline-06 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-07 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-08 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-09 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-10 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-11 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-12 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-13 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-14 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-15 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-16 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-17 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-18 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-19 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-20 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-21 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-24 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| alpha-releases/alpha-release-discipline-25 | sha-only | `scripts/check-release.py` | a447e8ff, 20dfeb73, 6a90ad24 |
| anthropic-local-messages/qwen36-anthropic-local-messages-01 | sha-only | `src/local_chat_api/anthropic.rs` | f96cb635, 3ac60e12 |
| graph-state/product-core-01 | sha-only | `tests/graph_oracle_qwen35.rs`, `tests/graph_state_qwen35.rs` | ca5ee6d5 |
| graph-state/product-core-06 | sha-only | `src/packed_decoder.rs`, `src/packed_generate.rs`, `src/packed_operators.rs`, `src/qwen35_head.rs` | acb81e4d, 9e736f9c, 6c4272a6, 391dc00a, 29cb6f92, 3ac60e12, f585b44c, 821d5ffd |
| graph-state/product-core-07 | sha-only | `src/graph_state/capability.rs`, `src/packed_decoder.rs`, `src/packed_operators.rs`, `src/qwen35_head.rs` | 9e736f9c, 6c4272a6, 391dc00a, d81d8f5e, 3ac60e12, f585b44c, 821d5ffd |
| graph-state/product-core-08 | sha-only | `src/packed_generate.rs`, `tests/graph_oracle_contract.rs`, `tests/oracle_qwen35.rs` | acb81e4d, e371f9e2, 391dc00a, 29cb6f92, 3ac60e12, f585b44c, ca5ee6d5 |
| local-chat-api/qwen36-local-chat-api-01 | sha-only | `src/local_chat_api.rs` | 938aa2e7, d6ec3d3a, 398ccf86, f96cb635, 4e9c3f69, bd62b1ea, 5c14b29e, 29cb6f92, 34161c0d, 3ac60e12, f585b44c |
| local-chat-api/qwen36-local-chat-api-02 | sha-only | `src/local_chat_api.rs` | 938aa2e7, d6ec3d3a, 398ccf86, f96cb635, 4e9c3f69, bd62b1ea, 5c14b29e, 29cb6f92, 34161c0d, 3ac60e12, f585b44c |
| local-chat-api/qwen36-local-chat-api-05 | sha-only | `src/local_chat_api/serve.rs` | 29cb6f92, 34161c0d |
| local-chat-api/qwen36-local-chat-api-06 | sha-only | `src/local_chat_api/serve.rs` | 29cb6f92, 34161c0d |
| local-chat-stream/qwen36-local-chat-stream-01 | sha-only | `src/local_chat_api.rs` | 938aa2e7, d6ec3d3a, 398ccf86, f96cb635, 4e9c3f69, bd62b1ea, 5c14b29e, 29cb6f92, 34161c0d, 3ac60e12, f585b44c |
| minicpm5-packed-moe/minicpm5-packed-moe-02 | sha-only | `src/minicpm5.rs` | d080be4a, 1e63a13f, a2278a2a, 1d8c0a39, 2688b75c |
| nvdriver-ci-lane/drv-lane-08 | sha-only | `scripts/check-local.sh` | fe3c941b, 9406d490, c8020744 |
| qwen36-chat/qwen36-packed-text-chat-02 | sha-only | `src/chat_template.rs` | f585b44c |
| qwen36-chat/qwen36-packed-text-chat-03 | sha-only | `src/lib.rs` | 398ccf86, bd62b1ea, 9e29c362, d81d8f5e, 22b39b17, 5bde13b3, b4191db5, 3ac60e12, f585b44c |
| qwen36-chat-generation/qwen36-chat-continuation-01 | sha-only | `src/qwen36_generate.rs` | 5c14b29e, f585b44c |
| qwen36-generation/qwen36-greedy-generation-01 | sha-only | `src/qwen36_generate.rs` | 5c14b29e, f585b44c |
| request-lifecycle/product-loopback-01 | sha-only | `src/local_chat_api/lifecycle.rs`, `src/local_chat_api/qwen35.rs`, `tests/request_lifecycle.rs`, `tests/support/qwen35_chat_budget.rs` | 938aa2e7, 398ccf86, f96cb635, df3f0315, 7de12ed9, 5cd2343d, c03c0770, 391dc00a, 44216c17, 29cb6f92, 9e29c362, 3ac60e12, f585b44c |
| request-lifecycle/product-loopback-02 | sha-only | `tests/support/qwen35_chat_budget.rs` | 3ac60e12 |
| request-lifecycle/product-loopback-08 | sha-only | `src/local_chat_api/exposure.rs`, `src/local_chat_api/exposure_scope.rs` | 34161c0d |
| residency-policy/product-efficiency-05 | sha-only | `src/residency/mod.rs` | d080be4a, 391dc00a, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| residency-policy/product-efficiency-06 | sha-only | `src/residency/route.rs`, `tests/residency_route.rs` | acb81e4d, f585b44c |
| residency-policy/product-efficiency-07 | sha-only | `src/residency/mod.rs`, `tests/residency_gather.rs` | d080be4a, 7de12ed9, c03c0770, 391dc00a, 44216c17, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| residency-policy/product-efficiency-08 | sha-only | `src/residency/mod.rs`, `tests/residency_gather.rs` | d080be4a, 7de12ed9, c03c0770, 391dc00a, 44216c17, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| residency-policy/product-efficiency-09 | sha-only | `src/residency/mod.rs`, `tests/residency_gather.rs` | d080be4a, 7de12ed9, c03c0770, 391dc00a, 44216c17, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| residency-policy/product-efficiency-10 | sha-only | `src/residency/mod.rs`, `tests/residency_gather.rs` | d080be4a, 7de12ed9, c03c0770, 391dc00a, 44216c17, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| residency-policy/product-efficiency-11 | sha-only | `src/residency/mod.rs`, `tests/residency_gather.rs` | d080be4a, 7de12ed9, c03c0770, 391dc00a, 44216c17, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| residency-policy/product-efficiency-12 | sha-only | `src/residency/mod.rs` | d080be4a, 391dc00a, 304cfe95, 29cb6f92, 3ac60e12, f585b44c |
| standard-sdk-interop/qwen36-standard-sdk-interop-01 | sha-only | `src/local_chat_api.rs` | 938aa2e7, d6ec3d3a, 398ccf86, f96cb635, 4e9c3f69, bd62b1ea, 5c14b29e, 29cb6f92, 34161c0d, 3ac60e12, f585b44c |
| text-contract/product-loopback-04 | sha-only | `src/local_chat_api/qwen35.rs` | 938aa2e7, 398ccf86, f96cb635, df3f0315, 7de12ed9, 5cd2343d, c03c0770, 391dc00a, 44216c17, 29cb6f92, 9e29c362, 3ac60e12, f585b44c |
## What the rebuild and the marker work left open

The rebuild cleared every hash-drift entry. The same pass then bound 41
requirements that had no proof before (165 -> 206 of 294). 88 requirements are
still unproven at this head. They are listed here with the reason, so the next
lane does not re-derive the search.

There is no honest binding for them in this session, for one of four reasons.

1. **The requirement is a record or vocabulary rule that no code enforces.**
   A gate row's shape, an evidence class, a disposition word, a cell label, an
   approval record, a support claim: these govern how a person writes a record.
   Nothing in `src/`, `crates/`, `scripts/`, `.github/` or `templates/` reads,
   assigns or refuses them. Binding a nearby file would claim an enforcement
   that does not exist.

   accelerated-inference/product-accelerator-01, -03, -04, -09, -11, -12, -13,
   evidence-envelope/ev-env-03, ev-env-04, ev-env-05,
   gpu-cell-separation/gpu-cell-01..04, p5-nvdriver-gate/p5-nv-01..05,
   gate-integrity/product-evidence-05, -06, -07, -10, -11, -12, -13, -21,
   gate-integrity/gate-int-05, baseline-ledger/product-evidence-01, -03, -08,
   matched-benchmark/product-measurement-05, -06, -07, -09, -10,
   release-evidence/local-inference-2026-01..11, release-readiness/product-release-04,
   -05, -06, -07, resource-accounting/product-measurement-12,
   expansion-qualification/product-release-01, -02, -03,
   parity-evidence/strata-parity-baseline-01, -02,
   aiggp-gate-wiring/evidence-governance-addenda-01, -02,
   openspec-sha-provenance/ops-sha-04, -05, test-double-scope/td-05,
   test-evidence/test-evidence-discipline-02, text-contract/product-loopback-07,
   local-chat-api/qwen36-local-chat-api-03, qwen36-gguf-probe/qwen36-gguf-foundation-04.

2. **The behaviour does not exist yet.** The requirement names a mechanism the
   tree has not built, so there is no artifact to hash. Each of these is already
   a registered follow-up in its own closure table.

   accelerated-inference/product-accelerator-19 (device-side scratch pooling and
   on-device Q8_K are PT-0027), -22 (PT-0043),
   device-qualification/product-accelerator-07, -08, -14,
   matched-benchmark/product-measurement-01, -02, -08 (the measure driver records
   a cell key before the first sample but enforces no keep-only-beyond-variance
   rule), gate-integrity/product-evidence-20, -21,
   nvdriver-ci-lane/drv-lane-05, cpu-verifier-replay/recover-cpu-verification-04.

3. **The implementation lives under `tests/`, which this lane does not own.**
   The proof surface scans `tests/**` for markers, so these become proven as
   soon as a marker is added there. They are not added here because another lane
   owns test citations.

   alpha-releases/alpha-release-discipline-01, -03, -04, -22 -> a marker in
   `tests/test_prevention.py`;
   alpha-releases/alpha-release-discipline-23 -> `tests/test_prevention.py` plus
   the docs-hygiene scan in `scripts/topology_hygiene.py`;
   gate-integrity/product-evidence-14 -> `tests/claim_double_policy.rs` and
   `tests/double_scope_policy.rs` (the td-04 / td-01..03 enforcers);
   test-evidence/test-evidence-discipline-03 and nvdriver-ci-lane/drv-lane-01 ->
   `tests/driver_lane_policy.rs` (the driver-install/load refusal needles);
   inkling2-global-prelude/inkling2-global-prelude-02 ->
   `tests/inkling2_prelude.rs`.

4. **The closure table names an artifact the proof surface cannot scan.**
   `openspec/changes/alternate-driver-support`'s `drv-lane-03` names
   `ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`. Discovery reads YAML only
   under `.github/workflows/`, `templates/github-workflows/` and
   `templates/gitlab-ci/`, and a marker in a `.yml.disabled` file is invisible to
   it in any case. Its only executable neighbour is `tests/driver_lane_policy.rs`
   (case 3). `drv-lane-01` is in case 3 for the same reason.

The gap manifest is mechanically consistent after this pass: `--gaps` reports 33
features, 24 implemented and 8 recorded-absent, with the independent acceptance
claim as its only failure. The 8 absences are `ev-env-04`, `p5-nv-03`, `td-01`,
`td-05`, `ops-sha-04`, `ops-sha-05`, `gate-wire-01`, `gate-wire-05`; the audit
instrument refuses to seal a manifest that still records an absence, so the seal
stays refused until the audit role rules on those eight. That is the honest
state, and this note does not seal it.
