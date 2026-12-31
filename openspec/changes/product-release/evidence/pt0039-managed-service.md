# PT-0039 evidence: the managed service and its measured configuration

Recorded 2026-12-31 on the laptop test cell (RTX 3050 Ti, 4 GB). This record
supports requirement `product-release-08`. It is a service and configuration
measurement, not a P5 qualification, a product speed claim or a comparison
against another engine.

## Install and service

The installer was exercised in a clean home and on the laptop account:

- a first install writes `engine.env` and `chat.json`, enables the user
  service and leaves it stopped until the configuration is edited;
- a second install keeps the operator's files, links the new version and
  keeps the previous version directory;
- re-installing the running version replaces the binary by rename and does
  not fail with `text file busy`;
- a missing or invalid model, tokenizer, port, device or context is named and
  the service does not start;
- `RUSTILIO_PORT="8091"` is accepted, and a model path containing a space is
  passed as one argument by the user manager;
- the service was restarted for every matrix row below, so no stale process
  held the port and every row used the configuration the service read.

The engine binary is revision `ef710b0`; the installer and unit are the
PT-0039 files. The model is Qwen3.8 2B Q6_K with its tokenizer, served through
`POST /v1/chat/completions` on loopback.

## KV cache and context matrix

Each cell is the mean of two requests. Prefill prompts were 23, 222 and 822
tokens; decode was a fixed 256-token completion. The server's own
`prefill_ms` and `total_ms` are the timing source; decode is
`(total_ms - prefill_ms)`.

| Context | KV type | 23-token prefill (tok/s) | 222-token prefill (tok/s) | 822-token prefill (tok/s) | Decode (tok/s) |
| --- | --- | --- | --- | --- | --- |
| 32768 | Q4_0 | 43.73 | 44.86 | 37.45 | 27.25 |
| 32768 | Q8_0 | 44.41 | 38.17 | 31.99 | 25.56 |
| 32768 | F16 | 44.93 | 35.35 | 26.65 | 24.24 |
| 16384 | Q4_0 | 45.24 | 37.84 | 34.18 | 25.91 |
| 16384 | Q8_0 | 44.72 | 36.78 | 31.62 | 24.71 |
| 16384 | F16 | 44.89 | 34.73 | 26.54 | 23.80 |

`Q4_0` is the fastest cache type for decode and for the 222- and 822-token prefill rows; the 23-token prefill cell is effectively tied across types. The 32K and 16K rows were run
in sequence, and the laptop's power cap and thermal state moved the later
rows, so the small difference between those two context settings is not a
context effect.

A separate alternating check removed the ordering question. Two rounds of
three 256-token decodes at each setting gave:

| Context | Decode samples (tok/s) | Median |
| --- | --- | --- |
| 2048 | 33.64, 27.67, 25.66, 26.17, 25.61, 25.50 | 25.92 |
| 32768 | 26.65, 25.66, 25.96, 26.45, 26.45, 25.48 | 26.21 |

The first request after a restart is the fastest; sustained decode settles
near 26 tok/s at both settings. The context cap does not allocate the KV
cache up front, and no warm speed difference was measured. The service is
left at `Q4_0`, context 32768, `max_new` 512.

## Tuning attempt

The prefill chunk constant was raised from 512 to 1024 to see whether fewer
weight-streaming passes would help an 822-token prompt. Three baseline runs
averaged 24.18 s and three runs with the larger chunk averaged 24.29 s, so
there was no improvement. The change was reverted, and the engine source and
the installed binary remain at `ef710b0` behaviour. The useful tuning is the
configuration above, not a source change.

## Published comparison

No published result for this exact model on this card was found. The closest
same-card published figure is a community llama.cpp report for LFM3 1.7B
QAD-Q4_0 on the RTX 3050 Ti Laptop 4 GB: 100.5 tokens/s generation and 2,198
tokens/s prompt processing
([llamaperf, llama.cpp on RTX 3050 Ti Laptop 4 GB](https://llamaperf.com/engine/llama-cpp#gpu-rtx-3050-ti-laptop-4gb)).
It is a different model and quantization, so it is context, not a controlled
head-to-head. This engine's measured 26–27 tokens/s decode and 35–45 tokens/s
prefill on this cell are not close to that published generation figure, and
the prefill gap is much larger. No competitor engine was built or run here.

## Functional task

Over the same HTTP surface the model was asked to write a Python CSV-average
script. It produced a complete 281-token answer in 9.85 s of server time
(1.43 s prefill, 8.43 s decode). The script printed `90.00` for a headerless
CSV and failed on a CSV with a header because it did not skip the header row;
that is recorded as a mixed result, not a pass.