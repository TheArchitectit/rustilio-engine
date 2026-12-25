# Qwen3.6 indexed memory and file-backed CPU execution

Snapshot record, 2026-12-25 — superseded lines marked.

The memory plan uses the exact GGUF descriptors from the [Strata v0.2.38 Qwen3.6 pack](qwen36-gguf.md). It does not read tensor weights or claim that the file it has indexed contains every packed byte. The Rust CLI and the independent `gguf` Python index agree on the logical length, tensor totals and the dense mixer shapes/counts below.

```bash
cargo run --release --locked --features gguf -- plan-qwen36 /path/to/model.gguf
PYTHON=/path/to/python bash scripts/check-qwen36-stack.sh
```

| Indexed scope | Exact bytes |
| --- | ---: |
| GGUF logical length | 22,853,663,008 |
| GGUF header and index | 10,991,392 |
| Packed payload total, 753 tensors including MTP | 22,842,671,616 |
| Prefix dense mixer weights, 19 packed matrices | 137,494,528 |
| Prefix dense mixer weights if retained FP32 | 513,277,952 |
| All 40 base-layer dense mixer weights, 190 packed matrices, excluding MTP | 1,374,945,280 |
| All 40 base-layer dense mixer weights if retained FP32, excluding MTP | 5,132,779,520 |
| Prefix's retained static FP32 weights in file-backed mode | 463,104 |
| Prefix's retained dense mixer FP32 weights in file-backed mode | 0 |
| Persistent FP32 recurrent and convolution payload per prefix session | 6,586,368 |
| FP32 KV payload per accepted prefix token | 4,096 |

The alternate `PreparedDecoderStack::prepare_file_backed_cpu` API uses the indexed source at step time for dense mixers, with no second prepared copy of the decoded tile; it drops each tile before loading the next. A dense tile is at most 256 rows on this path, at most 1,114,112 packed bytes and 4,194,304 bytes for its FP32 decoded payload at the observed shapes. The existing expert projection max decoded row request is also 4,194,304 bytes, a separate bound. Those sizes describe payloads, not all temporary allocations, allocator behavior, reads of other tensors or process memory. The file-backed path uses the same CPU math, MoE projections and rollback as the resident stack. ~~The current public file-backed stack is limited to four blocks on CPU.~~ (superseded 2026-12-25: the four-block limit is the fixed `PreparedDecoderStack` (`src/qwen36_block.rs:219`, a `[PreparedDecoderBlock; 4]` array) retained on this page as the resident-versus-file-backed regression fixture. The current public file-backed path is the 40-layer `PreparedBaseDecoder` (`src/qwen36_block.rs:361`) recorded in [the base decoder proof](qwen36-base.md). The real base depth is 40 layers, not four; both CPU paths cap positions at 1 to 1024.) The file supplied for steps must be the same indexed packed object. The range gate independently pins every span it reads; the planner is not an authentication or whole-file digest check.

## Observed CPU check

On the development Linux host, both modes passed the same [four-block proof](qwen36-stack.md) in separate test processes. Every block boundary and all 160 ordered expert choices matched at the same reported errors. Measured packed source reads and process high-water RSS from one run:

| Measurement | Resident | File-backed |
| --- | ---: | ---: |
| Packed bytes read when preparing the prefix | 137,957,632 | 463,104 |
| Reads when preparing the prefix | 240 | 22 |
| Packed bytes read in the five accepted steps and three injected late-failure attempts | 648,668,160 | 1,748,624,384 |
| Reads during the same steps | 921 | 2,665 |
| Largest one source read request during the same steps, including router | 2,097,152 | 2,097,152 |
| Linux process peak RSS (`VmHWM`) | 540,748 KiB | 39,976 KiB |

Steps exclude preparation and a separate laziness failure case; the RSS is for the entire corresponding test process, including its data and diagnostics. RSS varies across runs and is not OS page cache, total host memory, cold-disk throughput or a production capacity benchmark. It dropped here in exchange for more packed reads. The test built a sparse carrier with a logical 22,853,663,008 bytes and 430,829,568 filesystem-allocated bytes in this run. Only 465 verified ranges and the pinned 16 MiB header prefix were written, and a read guard denied holes. Filesystem allocation may vary. Repeated test reads can come from the OS cache; these counts are bytes read by the source abstraction, not device read totals.

In the additional lazy path check, a real block-3 output projection was unavailable at preparation time. File-backed prep still succeeded, but its first step failed before consuming a position; reinstating the verified range enabled the independent regression. Both execution modes also passed the existing late expert read rollback. The evidence on this page stops at four blocks rather than all 40; the later 40-layer file-backed run is recorded in [the base decoder proof](qwen36-base.md). Neither covers the optional MTP block, end-to-end text, actual device execution, throughput, or product parity.
