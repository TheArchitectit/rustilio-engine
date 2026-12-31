# Qwen3.6 raw prompt and complete vocabulary logits

Drop 11 takes the raw text `The capital` through the exact official Qwen3.6 tokenizer, the [verified file-backed 40-layer base decoder](qwen36-base.md), and the complete untied packed language head of the [Strata v0.2.38 checkpoint](qwen36-gguf.md). The CPU control reads bounded 512-row output tiles. The adapter is validated by running the same layer on the device against the independent oracle; that row is NOT_RUN. The whole matrix contains 248,320 rows, even though the official tokenizer contains 248,070 entries. The raw greedy rule evaluates every packed row and keeps the lowest ID on ties, using the same rule as the engine's generation loop. It does not silently clip output rows to the tokenizer inventory. The winning IDs for this case are both real decoded tokens. A request to decode an ID with no tokenizer entry fails instead of inventing text.

The official `tokenizer.json` is pinned to the [Qwen revision that supplied the model configuration](https://huggingface.co/Qwen/Qwen3.6-35B-A3B/resolve/345d467b117d1fd5eda9b879a5988de9ae5f47a7/tokenizer.json), 12,807,982 bytes, SHA-256 `5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42`. The CPU test and independent numerical reference use the exact IDs and check emitted pieces against the actual GGUF table. Like the Rust code, the Python tokenizer binding uses Hugging Face Tokenizers; this does not constitute an independent tokenizer algorithm. No chat template, manually inserted special token, or tokenizer family substitution is involved.

| Teacher-forced position | True input ID | Compared logits | Max integrated error | Exact next ID and decoded piece | Winner/runner-up gap |
| --- | ---: | ---: | ---: | --- | ---: |
| `The` | 760 | 248,320 | 3.70740891e-5 | 2614, ` following` | 1.05193023 |
| `The capital` | 6511 | 248,320 | 2.76565552e-5 | 314, ` of` | 1.70163334 |

Independent NumPy FP64 uses separately decoded GGUF tiles and independently computed terminal states, not the Rust output. It compares all 496,640 vocabulary logits and exact ordered top five on each prefix. In a separate head-only check using the independent terminal states, the largest logit error was `2.67028809e-5`. Both tests require finite outputs. Removing the final output range after a prefix is accepted proves that a late language-head failure leaves all 40 positions, recurrent matrices, convolution histories and accepted KV rows unchanged. Retry against restored verified bytes agrees with the reference. The two prompt IDs are teacher forced, not two tokens produced by a generation loop.

## Reproduce

```bash
PYTHON=/path/to/python bash scripts/check-qwen36-head.sh
```

Requires Rust, Python `gguf==0.19.0`, `numpy==2.2.6`, `tokenizers==0.22.2`, public pinned checkpoint access and sparse scratch. It fetches the prior base layer spans and 61 output spans totaling another 540,344,320 packed bytes. Together these are about 3.33 GB of selected tensor bytes, plus a 16 MiB pinned prefix and the separately pinned tokenizer. Each output tile range has an exact SHA-256 and collectively covers every language-head row. The file remains sparse, with unneeded experts, embeddings and MTP not fetched. Nothing here certifies the whole object, sustained or autoregressive generation, chat dialects, a device, or Strata parity.
