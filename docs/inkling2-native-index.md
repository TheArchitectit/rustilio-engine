# Inkling native pack metadata index

The optional `strata-native-index` Rust feature indexes the Inkling `.strata` v1.1 text trunk and expert directory, or the vision tensor catalog. It runs in the same library as the inference engine, but it is not an inference loader and is not connected to the model catalog or GGUF CPU graph. `NativeIndex` does not read weights. The separate `NativeTensorReader` offers bounded fixed-width and Q8_ROW Section 1 windows and scalar SF4/MX8 rows of Section 4. It does not request complete expert bodies, draft tensors, lossless tables, or images.

`NativeIndex::read` accepts a seekable reader and reads the 4 KiB leading frame, Section 0, and (for text) Section 3. It identifies a unique aligned, ordered-by-ID, non-overlapping layout from the frame and the input extent; a version string alone does not distinguish 4 KiB from 16 KiB. It checks Section 0 and Section 3 against their header digests before decoding, limits metadata reads and the Zstd window/output, checks a declared Zstd content size and checksum, and rejects out-of-range tensor/expert descriptors. In the manifest, only the trunk or vision descriptors are indexed. The available quantized trunk formats are indexed by explicit range; no quant block layouts are verified. The manifest identifies Vision-v2 even though that release file has header profile 2. Malformed input handling is deliberately stricter than upstream's legacy 4 KiB fallback.

| Pinned artifact | Page size | Header profile | Section 1 tensor entries | Section 3 expert entries / priority indices |
| --- | ---: | ---: | ---: | ---: |
| `Inkling-2-Mini-SQv2-20.strata` | 16 KiB | 1 | 646 | 3,072 / 3,072 |
| `Inkling-2-Mini-SQ-15.strata` | 4 KiB | 0 | 646 | 3,072 / 3,072 |
| `Inkling-2-Mini-SQ-10.strata` | 4 KiB | 0 | 646 | 3,072 / 3,072 |
| `Inkling-2-Mini-Vision-v2.strata` | 16 KiB | 2 | 422 | 0 / 0 |

Exact-range reference: [Strata's pinned native pack tree](https://huggingface.co/strata-engine/Inkling-2-Mini-Strata/tree/5623ceb47d7a01db827460ce1c23e7818a75661b) and [Strata v0.2.38 model documentation](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/docs/MODELS.md). An opt-in test uses independently acquired exact ranges and the unmodified tagged C++ reader output. It checks every directory and priority row and the exact decoded manifest against C++. It checks typed tensor counts and fields against a separate Rust JSON view of the C++-decoded manifest, not a second non-Rust tensor descriptor implementation. It also checks the three-read text or two-read vision limit. `INKLING_NATIVE_METADATA` points at the separately acquired `sq20`, `sq15`, `sq10`, and `vision` reference folders with the exact header, sections and reference output. No model or provider-range bytes are shipped. Digest checks on the two copied metadata sections do not authenticate a pack publisher or verify any unread bytes.

## Bounded Section 1 value reader

`NativeTensorReader::open` owns the same seekable reader used to index the file. With the underlying artifact unchanged, `read_fp32(name, start, count)` requests only that nonempty contiguous storage-order window from the supplied `Read + Seek`. A buffering adapter can read ahead from its underlying source; use a non-prefetching source if the underlying I/O must match the request. It preserves F32 bits and widens BF16 exactly. The limit is 1,048,576 elements per call (at most 4 MiB raw and 4 MiB decoded). The adapter rejects an unknown name, an unsupported quantized tensor, or an invalid window without reading Section 1. It returns no partial result on short/erroring input. It does not validate the full Section 1 digest or authenticate the reader; check complete file identity separately where needed.

The separate `exact_native_value_windows_match_independent_cpp_bits` gate uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_VALUES`. Across the four pinned packs, it checks nine fixed-width windows (26,148 exact provider bytes, 8,373 decoded values). The tagged C++ reader and tagged Inkling JSON parser choose the absolute ranges independently of Rust; the C++ reference decodes the captured bytes to FP32 bits. The Rust comparison checks all values by bit pattern and verifies that the supplied reader received the planned offsets and lengths, without any request for adjacent weight bytes. Sampling a vision tensor verifies native value access only, not a visual operation.

## Bounded Q8_ROW text values

`read_q8_row_fp32(name, row, start, count)` reads one rank-two text-trunk window. The packed tensor starts with all row scales as little-endian F32 values, followed by packed signed int8 values in row order. The reader checks the declared shape, exact packed length and bounds before requesting the selected four-byte scale and column slice. The count cap is the same as for the fixed-width reader. A non-finite scale is rejected before the code slice; no partial result is returned. Output is F32 `signed_code * scale`, with no BF16 downcast. `read_fp32` still refuses quantized input.

The `exact_q8row_windows_match_independent_cpp_bits` test uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_Q8_VALUES`. It checks the six SQ-10 and SQ-15 embedding/attention windows against C++ reference FP32 products from twelve exact provider ranges (3,830 bytes, 3,806 products). The tagged C++ file reader and Inkling JSON parser independently set the ranges. The Rust test observes two calls per window with its exact-fill adapter, one for each logical `read_exact` span. A partial-fill reader can need more calls, and a buffering adapter can request more underlying bytes. This does not verify GPU reduction, BF16 downcast, a full digest, or any expert codec. SQv2-20 and Vision-v2 are covered by the separate fixed-width gate, not this one.

## Scalar SF4/MX8 expert rows

`read_native_expert_row_fp32(layer, expert_id, matrix, row)` uses the physical layer and local expert ID, not the directory rank or VRAM priority. `NativeExpertMatrix::GateUp` exposes original packed row order and `Down` exposes a row of the down matrix. The reader uses the manifest's hidden and intermediate dimensions, checks both matrix regions against the indexed expert body, and refuses mixed or unsupported codecs. It requests only the row's packed values and scale bytes (plus the selected SF4 outer scale pair). These are two or three logical spans at the supplied `Read + Seek` interface; the adapter can partial-fill or prefetch. The shared 1,048,576-value cap bounds an expert row's columns. The reader hashes neither Section 1 nor Section 4. Scalar FP32 parity is for accepted inputs: this reader rejects a non-finite or negative SF4 numerator, a non-finite or non-positive denominator, or a non-finite ratio before requesting packed values or block scales, while the tagged path divides without these guards. This is not its SIMD dot or any inference backend's rounding path.

The opt-in `exact_native_sf4_mx8_rows_match_tagged_scalar_decoder` gate uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_EXPERT_VALUES`. In SQv2-20 it checks three SF4 and three MX8 rows at the head/tail of stored gate/up or down matrices, selected by local expert ID and physical layer. Exact provider replays contain 15 spans, 9,204 bytes. Rust matches all 11,520 decoded FP32 bit patterns against the compiled, unchanged tagged scalar codecs. No expert dot, activation, routing, whole-body integrity or device behavior is tested by this gate.

Default tests require no model or network:

```sh
cargo test --locked --features strata-native-index --test strata_native_index
```

Full native loading and weight integrity, remaining quantized codecs, expert execution, text/vision inference, DFlash, device acceptance, and the separate linked GGUF repeated-visit numerical gate remain open.
