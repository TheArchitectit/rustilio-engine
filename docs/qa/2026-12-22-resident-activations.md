# Resident activation audit | 2026-12-22

## Baseline and gaps

Reviewed the complete small Drop 02 tree at `8361d8508d4bbf89862af26a3a23c502ed0d7cdc`, imported over remote main `f1955b4fc0f87922320f0160ae39af01faf6623d`. The baseline passed 17 CPU-only and 16 all-feature tests, formatting, Clippy and its optimized CUDA build. It contained no OpenSpec package or project-local gate beyond the documented Cargo commands. Confirmed `src/cuda.rs` allocated and moved vectors at each call to `apply_resident`, and `src/fixtures.rs` did ReLU and the residual add on the host. No CI result was used as evidence.

## New build evidence

- Rust 1.100.1, Linux x86-64. `bash scripts/check-local.sh`: 22 CPU-only and 21 all-feature tests passed, zero failures and zero ignored, plus formatting, Clippy and optimized CUDA build. CPU fixtures: bigram `[1, 2]`, residual `[2, 1]`, contextual `[1]`, all EOS. Prepared CPU logits match the separate unprepared fixture math; an explicit changing-width skip pipeline has independently computed outputs and an interleaved repeat test.
- NVRTC 12.8 Update 1 compiled the exact source to PTX 8.7 for `compute_89`. NVIDIA `ptxas` 12.8.93 assembled `matvec_f32`, `relu_f32` and `add_input_f32` for `sm_89`.
- The actual `check-cuda 0` command exited 1 at the unavailable driver library. No kernels ran and no CPU fallback occurred. The device gate must still prove uploaded weight reuse, all five interleaved workspace evaluations against the 257-wide analytic oracle, end-to-end fixture logit/token parity, and target compatibility. No device performance is claimed.

## Code-to-spec check

`src/pipeline.rs` validates the layout before any backend can consume it. `src/cuda.rs` gives each workspace separate exact-size buffers; its layer loop has no host transfer or new device allocation. Its unsafe launches are limited to checked widths, one owner per written element, same-stream ordering and distinct output/skip input. Tests cover invalid layouts and input widths, wrong backend output width, proper failure propagation, weight ownership, and repeat behavior. The direct CUDA matrix helper is separate and retains its per-call input and output allocation. The ZIP's apply script is checked separately against the exact main-only import and fail-closed guard cases. See the matching OpenSpec traceability file for the unintegrated RedEye extension and hardware gate.
