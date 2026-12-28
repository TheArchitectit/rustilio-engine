> Historical only: `2f48f3c70173b3ce40216c83735c348e43f1dfe4` (`openspec/proposals/tree-inventory/id-map.md`). Not current evidence, instructions or authorization.

# Proposed requirement-ID and disposition map

**Queue item:** 4 (see `openspec/AUTOMATED-RUN-QUEUE.md`).

**Status:** **applied 2026-12-24 (decision D-1).** The 55 proposed IDs were
inserted under their requirement headings, and every unbound requirement
received a `NOT_RUN` disposition. No `// spec:` binding was added: an ID is a
name, not evidence.

The scheme is one prefix per change (the change slug), with a two-digit requirement index. `alternate-driver-support` keeps its existing `drv-sel-*` / `drv-lane-*` IDs. Proposed dispositions are `NOT_RUN` with owner `unassigned (D-1)` and no expiry; a marker may only replace that row after the behavior is demonstrated.

## Summary

- Requirements across the tree: **67**
- Existing IDs (alternate-driver-support): **12**
- Proposed new IDs: **55**
- Duplicate proposed IDs: **0** (none)
- Existing coverage: 9/12 alternate-driver requirements marker-covered; 3 carry `NOT_RUN` dispositions; the other 55 requirements have no ID.

## Map

| Proposed ID | Change | Capability | Requirement | Current | Proposed disposition | Owner | Expiry |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `drv-sel-01` | `alternate-driver-support` | `cuda-driver-selection` | Explicit CUDA request fails closed | `drv-sel-01` | keep existing state | unassigned (D-1) | unset |
| `drv-sel-02` | `alternate-driver-support` | `cuda-driver-selection` | CPU is never substituted for an unavailable CUDA backend | `drv-sel-02` | keep existing state | unassigned (D-1) | unset |
| `drv-sel-03` | `alternate-driver-support` | `cuda-driver-selection` | Selection is explicit in the build | `drv-sel-03` | keep existing state | unassigned (D-1) | unset |
| `drv-sel-04` | `alternate-driver-support` | `cuda-driver-selection` | Probe reports only observed runtime facts | `drv-sel-04` | keep existing state | unassigned (D-1) | unset |
| `drv-sel-05` | `alternate-driver-support` | `cuda-driver-selection` | Probe failure is distinguishable from parity failure | `drv-sel-05` | keep existing state | unassigned (D-1) | unset |
| `drv-sel-06` | `alternate-driver-support` | `cuda-driver-selection` | Selection performs no host driver mutation | `drv-sel-06` | keep existing state | unassigned (D-1) | unset |
| `drv-lane-01` | `alternate-driver-support` | `nvdriver-ci-lane` | Lane runs only on a pre-provisioned host | `drv-lane-01` | keep existing state | unassigned (D-1) | unset |
| `drv-lane-02` | `alternate-driver-support` | `nvdriver-ci-lane` | The lane never installs or loads a driver | `drv-lane-02` | keep existing state | unassigned (D-1) | unset |
| `drv-lane-03` | `alternate-driver-support` | `nvdriver-ci-lane` | Lane evidence states what executed | `drv-lane-03` | keep existing state | unassigned (D-1) | unset |
| `drv-lane-04` | `alternate-driver-support` | `nvdriver-ci-lane` | Support claims name their tested cell | `drv-lane-04` | keep existing state | unassigned (D-1) | unset |
| `drv-lane-05` | `alternate-driver-support` | `nvdriver-ci-lane` | Lane promotion is a recorded decision | `drv-lane-05` | keep existing state | unassigned (D-1) | unset |
| `drv-lane-06` | `alternate-driver-support` | `nvdriver-ci-lane` | No credentials, keys or firmware in the tree | `drv-lane-06` | keep existing state | unassigned (D-1) | unset |
| `inkling2-coda-continuation-01` | `inkling2-coda-continuation` | `inkling2-coda-continuation` | Interior layer-19 coda residual | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-coda-entry-01` | `inkling2-coda-entry` | `inkling2-coda-entry` | Controlled Inkling first coda visit | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-coda-exit-01` | `inkling2-coda-exit` | `inkling2-coda-exit` | Final global coda visit | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-coda-head-link-01` | `inkling2-coda-head-link` | `inkling2-coda-head-link` | Atomic controlled coda and head | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-coda-q8-01` | `inkling2-coda-q8` | `inkling2-coda-q8` | Checked Q8_0 coda visit | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-coda-tail-static-01` | `inkling2-coda-tail-static` | `inkling2-coda-tail-static` | Atomic last two sliding coda visits | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-first-core-global-01` | `inkling2-first-core-global` | `inkling2-first-core-global` | First-pass global core visit with three depth entries | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-first-core-static-01` | `inkling2-first-core-static` | `inkling2-first-core-static` | Bounded first-pass physical static core segment | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-first-core-visit-01` | `inkling2-first-core-visit` | `inkling2-first-core-visit` | First packed loop visit extends the prelude | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-first-pass-completion-01` | `inkling2-first-pass-completion` | `inkling2-first-pass-completion` | Final global visit of first core pass | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-first-swa-01` | `inkling2-first-swa` | `inkling2-first-swa` | Real layer-zero static sliding attention | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-first-swa-02` | `inkling2-first-swa` | `inkling2-first-swa` | Failure atomicity | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-full-output-head-01` | `inkling2-full-output-head` | `inkling2-full-output-head` | All unpadded Inkling output scores | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-global-prelude-01` | `inkling2-global-prelude` | `inkling2-global-prelude` | Exact packed global attention boundary | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-layer-zero-01` | `inkling2-layer-zero` | `inkling2-layer-zero` | Complete first physical Inkling layer | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-layer-zero-02` | `inkling2-layer-zero` | `inkling2-layer-zero` | Layer state transaction | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-packed-moe-01` | `inkling2-packed-moe` | `inkling2-packed-moe` | Bounded Inkling GGUF indexing | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-packed-moe-02` | `inkling2-packed-moe` | `inkling2-packed-moe` | Checked Inkling routed expert transform | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-raw-tokenizer-01` | `inkling2-raw-tokenizer` | `inkling2-raw-tokenizer` | Exact supported Inkling tokenizer artifact | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-raw-tokenizer-02` | `inkling2-raw-tokenizer` | `inkling2-raw-tokenizer` | Explicit raw control parsing | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-raw-tokenizer-03` | `inkling2-raw-tokenizer` | `inkling2-raw-tokenizer` | Lossless valid token bytes and checked text decode | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-repeat-entry-controller-01` | `inkling2-repeat-entry-controller` | `inkling2-repeat-entry-controller` | First repeated-layer cross-pass controller operators | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-sampled-output-head-01` | `inkling2-sampled-output-head` | `inkling2-sampled-output-head` | Isolated Inkling output depth and sampled logits | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-second-core-block-boundary-01` | `inkling2-second-core-block-boundary` | `inkling2-second-core-block-boundary` | First core pass second block boundary | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-static-prelude-01` | `inkling2-static-prelude` | `inkling2-static-prelude` | Depth mixing across packed static layers | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-static-prelude-02` | `inkling2-static-prelude` | `inkling2-static-prelude` | Atomic static prelude step | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-text-chat-prompt-01` | `inkling2-text-chat-prompt` | `inkling2-text-chat-prompt` | Named effort and text-history framing | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-text-chat-prompt-02` | `inkling2-text-chat-prompt` | `inkling2-text-chat-prompt` | Named effort and generation boundary | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-text-chat-prompt-03` | `inkling2-text-chat-prompt` | `inkling2-text-chat-prompt` | Structural controls stay separate from literal content | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-text-output-dialect-01` | `inkling2-text-output-dialect` | `inkling2-text-output-dialect` | Token-aware text and reasoning | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `inkling2-text-output-dialect-02` | `inkling2-text-output-dialect` | `inkling2-text-output-dialect` | Stop and failure boundaries | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-anthropic-local-messages-01` | `qwen36-anthropic-local-messages` | `anthropic-local-messages` | Local plain-text Anthropic Messages | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-attention-recurrence-01` | `qwen36-attention-recurrence` | `qwen36-operators` | Stateful Qwen3.6 CPU components | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-chat-continuation-01` | `qwen36-chat-continuation` | `qwen36-chat-generation` | Independently verified packed Qwen3.6 chat feedback | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-decoder-block-01` | `qwen36-decoder-block` | `qwen36-block` | Complete recurrent decoder-block behavior | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-file-backed-01` | `qwen36-file-backed` | `qwen36-memory` | Exact indexed memory categories and bounded file-backed execution | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-four-block-stack-01` | `qwen36-four-block-stack` | `qwen36-prefix` | Exact first four Qwen3.6 text decoder blocks | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-gguf-foundation-01` | `qwen36-gguf-foundation` | `qwen36-gguf-probe` | Bounded GGUF index inspection | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-gguf-foundation-02` | `qwen36-gguf-foundation` | `qwen36-gguf-probe` | Checked common-backend projection | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-gguf-foundation-03` | `qwen36-gguf-foundation` | `qwen36-gguf-probe` | Exact routed and shared FFN behavior | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-greedy-generation-01` | `qwen36-greedy-generation` | `qwen36-generation` | Real raw-text Qwen3.6 shared generation | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-local-chat-api-01` | `qwen36-local-chat-api` | `local-chat-api` | Verified local non-streaming chat | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-local-chat-stream-01` | `qwen36-local-chat-stream` | `local-chat-stream` | Live local SSE text | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-packed-text-chat-01` | `qwen36-packed-text-chat` | `qwen36-chat` | Pinned Qwen3.6 plain-text chat requests | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-packed-text-chat-02` | `qwen36-packed-text-chat` | `qwen36-chat` | Shared chat termination | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-standard-sdk-interop-01` | `qwen36-standard-sdk-interop` | `standard-sdk-interop` | Official SDK interoperability on loopback | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-streamed-base-01` | `qwen36-streamed-base` | `qwen36-streamed-base` | Verified file-backed CPU base decoder state evolution | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `qwen36-vocabulary-head-01` | `qwen36-vocabulary-head` | `qwen36-vocab` | Verified real packed head on a raw Qwen3.6 prefix | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `session-resident-activations-01` | `session-resident-activations` | `resident-fp32-pipeline` | Validate the complete FP32 pipeline layout | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `session-resident-activations-02` | `session-resident-activations` | `resident-fp32-pipeline` | Keep intermediate CUDA activations in the request workspace | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `session-resident-activations-03` | `session-resident-activations` | `resident-fp32-pipeline` | Preserve fixture generation and separate hardware evidence | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `smollm2-cpu-01` | `smollm2-cpu` | `smollm2-cpu` | Verified CPU checkpoint | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `smollm2-cpu-02` | `smollm2-cpu` | `smollm2-cpu` | Isolated decode in the shared runtime | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `strata-parity-baseline-01` | `strata-parity-baseline` | `parity-evidence` | Pinned product comparison | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |
| `strata-parity-baseline-02` | `strata-parity-baseline` | `parity-evidence` | Proof before product parity | — | `NOT_RUN` (no marker) | unassigned (D-1) | unset |

## Application record (2026-12-24)

Decision **D-1** applied. 55 IDs were inserted across 39 change packages, and
`.guardrails/spec-dispositions.json` now holds 58 rows: the 55 adopted IDs plus
the three pre-existing lane rows, whose missing expiry is marked `unset`.

- `openspec validate --all --strict`: **40/40**.
- Traceability: **9/67 covered, 58 dispositioned, 0 unhandled**.
- Source markers added: **0**. An ID names a requirement; it does not prove it.

## Applying a future map

1. Owner reviews the prefix scheme and each `NOT_RUN` reason.
2. Add one `<!-- id: -->` line under each requirement heading.
3. Add only the source markers whose tests you can name; leave the rest
   `NOT_RUN` in `.guardrails/spec-dispositions.json` with owner and expiry.
4. Run `openspec validate --all --strict` and the traceability gate; do not
   enable blocking before the uncovered set is dispositioned.

## What this is not

- Not a binding: a proposed ID is a name, not evidence.
- Not a green gate: adding 55 IDs without markers or dispositions would make the traceability report larger, not better.
