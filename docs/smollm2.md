# Run the SmolLM2 135M test-phase control

This is a raw-text completion bring-up, not a chat or Strata-family adapter. Use the pinned 135M-parameter checkpoint on the CPU reference backend as a test-phase control. The adapter is validated by running its layer on the device against the independent oracle; that row is NOT_RUN. The source bundle contains no model weights and no Strata code. The [model card at the exact revision](https://huggingface.co/HuggingFaceTB/SmolLM2-135M-Instruct/raw/12fd25f77366fa6b3b4b768ec3050bf629380bac/README.md) declares Apache-2.0; [revision metadata](https://huggingface.co/api/models/HuggingFaceTB/SmolLM2-135M-Instruct/revision/12fd25f77366fa6b3b4b768ec3050bf629380bac?blobs=true) identifies the Safetensors bytes. The adapter accepts just that revision. Its three runtime files are configuration, tokenizer, and one Safetensors file; the independent oracle also needs tokenizer metadata.

## Acquire the checkpoint and complete text

From repo root, with the per-session setup from
[Before every rebuild](../CONTRIBUTING.md#before-every-rebuild), Python 3.10 or
compatible, and about 260 MiB on disk for model assets:

```sh
python3 scripts/fetch-smollm2.py "$HOME/rustilio-models/smollm2-135m"
python3 -B scripts/rebuild.py -- cargo run --release --locked --features smollm2 -- text cpu \
  "$HOME/rustilio-models/smollm2-135m" 'The capital of France is' 6
```

The cargo run is one wrapped rebuild. This CPU path is test-phase bring-up for
the GPU-only open-GGUF product target, not a product backend or serving mode.

The acquire command reads only pinned public files, checks length and SHA-256, and refuses to overwrite existing files. Use a local filesystem that permits hard links so it can publish verified downloads without replacing other files. You may instead place the verified files yourself; see byte counts and digests in `scripts/fetch-smollm2.py`. Inference does not download files or invoke Python; Cargo may fetch code dependencies on the first build. The model has about 513 MiB of FP32 weights in memory after preparation. Allow extra memory for loading and activations; no memory benchmark is claimed. The effective context is capped at 1024 total tokens in this cut. Prompts are encoded without automatic special-token insertion; no chat template is applied. The default output limit is 16 tokens. The text completion goes to stdout; stop reason and number of generated tokens go to stderr. Use modest output limits.

## Independent check

The oracle for this checkpoint is the stdlib-only reference that reads the checkpoint files and does the math; the device run is compared against it. The Transformers cross-check below is a once-per-change control, not the validation, and uses Python 3.10, CPU PyTorch `2.8.0+cpu` and Transformers `4.57.6`. In a fresh virtual environment, install CPU PyTorch from its official index and Transformers from PyPI; if your host cannot install those versions, report the gate as not run rather than reusing golden results. Do this on a development host, not by changing the GPU test host.

```sh
python3 -m venv "$HOME/.venvs/rustilio-oracle"
"$HOME/.venvs/rustilio-oracle/bin/pip" install --index-url https://download.pytorch.org/whl/cpu 'torch==2.8.0'
"$HOME/.venvs/rustilio-oracle/bin/pip" install 'transformers==4.57.6' 'numpy<3'
export PYTHON="$HOME/.venvs/rustilio-oracle/bin/python"
python3 -B scripts/rebuild.py -- bash scripts/check-smollm2.sh \
  "$HOME/rustilio-models/smollm2-135m"
```

The oracle script drives cargo tests, so it is wrapped as one rebuild run.

The gate recomputes full prefixes offline in independent eager FP32 Transformers, with no reference KV cache, no pickle weights, and no remote model code. Rust compares every vocabulary logit at prefill and two decode steps per prompt while interleaving requests on a single prepared model. Tolerances are `1e-3 + 1e-4 * abs(reference)`, with exact token IDs, decoded strings and stop reasons. It also checks invalid inputs at the runtime boundary and real CLI output. Regular `cargo test` explicitly skips the real-checkpoint case unless the separate command runs. This is not a general model quality, speed, long-context, CUDA, or Strata parity claim.
