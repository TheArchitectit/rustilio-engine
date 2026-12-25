# Inkling-2-Mini controlled Q8_0 coda visit

Physical layer 20 (virtual visit 44, zero-based) is the first coda layer in the pinned GGUF with Q8_0 expert weights and no side scale tensors. The explicit layer-20 operator rejects inconsistent shapes, mixed types or unexpected side scales, without changing scaled NVFP4 binding for layers 18 and 19. It keeps the five-way interior mixes and additive attention residual, with its own causal state.

The [pinned Strata release](https://github.com/Niko1221/Strata/releases/tag/v0.2.38) uses unit side scales when the expert tensors have no scales and keeps native Q8_0 expert bytes. The [pinned external GGUF](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Inkling-2-Mini-UD-Q4_K_XL.gguf) contains this layout in layers 20 through 23. Only layer 20 is implemented here. *(Superseded 2026-12-25: layers 21 through 23 are now implemented; see [coda-tail-static](inkling2-coda-tail-static.md) and [coda-exit](inkling2-coda-exit.md).)*

Two independent provider acquisitions matched all 76 ranges (266,915,840 bytes), for five controlled positions and 28 distinct experts. Final hidden errors were approximately `4.039e-4` isolated and `2.560e-4` on a real Rust 18-to-20 link under controlled initial substitution. A denied last read preserves layer-20 position and allows bitwise retry. This proof does not use the actual repeated predecessor, remaining coda, output head or device execution.

## Reproduce the proof

The author ran the complete provider proof with Python 3.10.12, [`gguf==0.19.0`](https://pypi.org/project/gguf/0.19.0/) and [`numpy==2.2.6`](https://pypi.org/project/numpy/2.2.6/). Use these package versions together. Independent review used `gguf==0.19.0` to parse a separately fetched prefix and inspect the expert tensor formats; `gguf==0.18.0` cannot parse the prefix's GGML type 40.

The wrapper needs the retained or generated layer-18 and layer-19 proof bundles (prefix, oracle and packed ranges), not just the source checkout. Generate them with `scripts/check-inkling2-coda18.sh` and `scripts/check-inkling2-coda19.sh` if they are not retained.

Run `PYTHON=/path/to/proof/python bash scripts/check-inkling2-coda20.sh layer18-proof layer19-proof new-output-directory [retained-layer20-proof]`. Public Rust operator only; no CLI, serving API or release change.
