# Inkling native pack metadata index

The optional `strata-native-index` Rust feature indexes the Inkling `.strata` v1.1 text trunk and expert directory, or the vision tensor catalog. It runs in the same library as the inference engine. The index itself does not run inference, register a model in the catalog, or change the GGUF CPU graph. `NativeIndex` does not read weights. The separate `NativeTensorReader` offers bounded fixed-width and Q8_ROW Section 1 windows and scalar SF4/MX8 rows of Section 4. It can evaluate one expert directly or route and reduce eight experts for one caller-supplied vector. Each complete body is one logical span at the supplied `Read + Seek` interface. `NativeTensorReader` does not read draft tensors, lossless tables, or images, and does not verify Section 4 digests.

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

## Single native expert, scalar CPU

`eval_native_expert_scalar_fp32(layer, expert_id, input)` uses the same indexed geometry and ID checks as the row reader. It accepts only Inkling-2-Mini hidden size 2,304 and expert intermediate size 1,152, either homogeneous SF4, homogeneous MX8, or independently chosen S2_K through S5_K gate/up and down codes, and a finite 2,304-element FP32 caller vector. It checks both matrix regions and a 16 MiB complete body cap (including padding) before reading weights. It requests the one complete indexed body as a logical span at the supplied `Read + Seek` interface; a reader may short-fill or prefetch. For SF4 it then checks both outer scale pairs before computing, and S_K has its own guarded path below. A read error, invalid scale pair, or non-finite dot returns an error without returning partial values. This is not a Section 4 digest check.

The scalar path follows the pinned tagged packed dot association per codec, adjacent gate/up pairs, SiTU (4, 25), and the down projection. It returns only that expert's FP32 output, with no routing, expert reduction, graph integration, SIMD, device parity or generation claim. The provider gates use `INKLING_NATIVE_FULL_EXPERT` and `INKLING_NATIVE_METADATA`: two selected SQv2-20 bodies (one per codec) and two controlled dyadic input vectors per body. They verify 23,040 FP32 bits across intermediate phases and final output against the tagged scalar C++ reference, including an indexed reader comparison of 9,216 final output bits. The controlled inputs are not live hidden states. Other packs, hosts and numerical paths are not covered by the sampled bit comparison.

## One routed native layer, scalar CPU

`eval_native_routed_experts_scalar_fp32(layer, input)` accepts one finite 2,304-element FP32 vector at the pre-normalized MLP input boundary. It requires the tagged 128-expert, top-eight, route-scale-8, no-shared-expert profile, intermediate size 1,152, and the layer's exact F32 router tensors. It requests the complete router weight and bias as two logical spans. The tagged scalar four-accumulator projection feeds sigmoid; correction bias affects selection only, ties favor a lower local ID, and each of the eight route-scaled weights is `p * (8 / (rank_order_sum(p) + 1e-20))` using unbiased sigmoid probabilities. All eight weights can be zero after sigmoid underflow. Each selected expert must use a supported body layout from the single-expert reader, and all eight body descriptors are checked before the first body request. Unsupported selected codecs return an error, even if other experts in the pack are supported.

The method requests and evaluates one selected complete body at a time using the single-expert reader's 16 MiB per-body limit. On success it returns logits by local expert ID, selected IDs and weights in ascending local ID order, and FP32 output reduced in that order, as in the tagged CPU path. No partial values are returned. This reader does not compute normalization, ShortConv, residual, multi-token scheduling or graph execution; it does not authenticate either weight section. An adapter may short-fill or prefetch beyond the logical spans.

The opt-in `exact_native_routed_scalar_matches_tagged_cpu` gate uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_ROUTED_EXPERTS`. It checks one controlled caller vector for each of SQv2-20 physical layers 0 (SF4) and 20 (MX8), comparing 256 logits, 16 selected IDs and weights, and 4,608 reduced outputs against the tagged scalar C++ path. Across both cases it checks four router spans and sixteen exact body spans, 104,072,192 bytes total. It rejects out-of-scope selected codecs before body reads and tests short-body failure after seven successful experts, followed by a successful retry after repairing and reopening the source. Exact parity evidence is for the sampled accepted finite inputs and scalar cases. It does not cover the tagged backend's handling of invalid logits, scores or non-finite reductions, native model hidden states, devices or generation.

## Native S_K expert bodies

Whole-expert evaluation also supports S2_K, S3_K, S4_K and S5_K. Gate/up uses 256-weight native superblocks and group-of-64 Q8_1 activations. The native body stores leading FP16 MACaQ scale operands, not inverses. Before group-of-64 activation quantization, the down path multiplies each SiTU value by `1.0 / fp16_scale`, then projects adjacent packed row pairs. Gate/up and down may use different S_K codes in the supported set. Mixed SF4/MX8/S_K within one body and other codes are unsupported. Packed spans, complete body cap and finite inputs/error outcomes are still guarded. Non-positive or non-finite inverse-scale operands, non-finite superblock scales and non-finite activation or projection arithmetic fail without output. The S_K path does not add a public weight-row decoder for these codecs, or alter GGUF math.

The opt-in S_K tests use `INKLING_NATIVE_METADATA`, `INKLING_NATIVE_SK_EXPERTS` and `INKLING_NATIVE_SK_ROUTED`. SQ-10 and SQ-15 supply all six observed S_K code pairs across six complete bodies (22,388,736 bytes per acquisition), two controlled vectors per body, 69,120 phase bits and 27,648 indexed final bits, with overlap between those counts. A separate route-and-reduce replay at physical layer 20 of each pack includes mixed S3_K/S2_K experts in SQ-10. Across those two routed cases there are 20 ranges, 59,188,224 bytes, 256 logit bits, 16 selected IDs and weight bits, and 4,608 reduced FP32 bits. Both references use the tagged scalar C++ CPU paths. Bit parity applies to the sampled accepted finite scalar inputs, not live native model activations, device execution or generation.

## One causal native MLP boundary, scalar CPU

`start_native_scalar_mlp(physical_layer)` starts one zero-history session for one layer and reader. It requires the tagged static four-tap profile and RMS epsilon `1e-6`, verifies the router, norm weight and convolution tensor descriptors before reading their data, and reads the norm and static taps as two logical spans. The session exclusively borrows its reader; it does not manage multiple layers, virtual visits or slots. Each `step(pre_norm, residual)` takes two finite 2,304-element caller vectors: the input to MLP RMS normalization after AttnRes mixing and the MLP controller when present, and the separate residual vector. It runs the native scalar RMS operation, the existing top-eight routed expert path, static ShortConv and residual add. It does not compute attention or controllers, accept external history, or run a full graph. Per-step reads retain the existing router/body constraints. A reader can partial-fill or prefetch beyond the logical spans.

The tagged CPU path widens the three previous BF16 lags, consumes four static weights per channel in oldest-lag to current order, and rounds the newest reduced expert output to BF16 with ties to even. The session advances the lag bank only after all reads, routing, reduction, convolution, residual output and BF16 storage checks succeed. Input, I/O, or non-finite arithmetic errors return no partial output and do not advance history. This native BF16 boundary is not a change to any held GGUF numerical acceptance rule.

`exact_native_scalar_mlp_boundary_matches_tagged_causal_history` uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_MLP_BOUNDARY`. At SQv2-20 physical layer 0 and SQ-10 layer 20, four controlled positions per layer compare 74,816 FP32 bits and 64 selected IDs, and 55,296 stored BF16 history bits after each successful position. Selectively acquired data spans contain 113,155,072 unique bytes per replay. The test checks logical source requests, injects a last-expert read failure after a previous successful position, proves full history rollback, retries on the same session, and verifies a fresh session starts at zero. These sampled accepted scalar cases are not native hidden states, full artifact integrity, model inference, device, or generation parity.

## Text token entry and output head, scalar CPU

`read_native_text_embedding_scalar(id)` checks the native text profile (2,304 hidden dimensions, 201,024 padded rows, 200,058 text IDs, RMS epsilon `1e-6`) and reads the F32 embedding norm plus one BF16 or Q8_ROW embedding. Q8_ROW requests the chosen row's scale and signed codes separately. The result includes both the decoded row and its RMS-normalized values. An ID at or above 200,058 is rejected before weight reads. This does not tokenize text or process image embeddings.

`eval_native_text_head_scalar(input)` additionally requires a final logit softcap of 30. It accepts a finite, caller-supplied post-depth-mix, pre-RMS vector, reads the final F32 RMS weight, and computes the tagged scalar dense dot and softcap for every unpadded BF16 or S6_K head row. It returns the normalized vector, scores in ascending token-ID order, and the highest-scoring ID, favoring the lower ID on ties. Pack geometry is checked before weight reads. At the supplied `Read + Seek` interface, the head requests at most 128 packed rows per tile and no padding rows; buffering adapters can make their own I/O requests. This is a complete unpadded score vector, not a low-latency claim: it still scans all unpadded head rows. A read error or non-finite math returns no partial result. S6_K is a head codec in this slice, not an expert codec.

The opt-in `exact_native_token_boundaries_match_tagged_scalar_cpu` uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_TOKEN_BOUNDARIES`. SQ-10 (Q8_ROW embedding/S6_K head) and SQv2-20 (BF16/BF16) each cover six text IDs and a controlled pre-head vector. Rust matches 460,020 F32 bit patterns in total, plus both winning IDs, and checks every logical weight request. The tagged scalar C++ reference used 120 provider ranges (1,278,448,980 bytes per paired replay). No native hidden state, full artifact verification, model loading, sampling, device, or generation is covered. The GGUF path and BF16 numerical hold are unchanged.

## Attention input RMS and projections, scalar CPU

`eval_native_attention_projections_scalar(physical_layer, inputs)` accepts one controlled token's post-depth-mix, post-controller attention inputs. It requires the Inkling-2-Mini profile with 24 physical layers, hidden size 2,304, 24 query heads, eight K/V heads, head size 128, relative dimension 16, four ShortConv taps, and RMS epsilon `1e-6`. It uses the manifest's validated local layer list. Local attention may take a single shared vector (normalized once) or separate Q/K/V vectors using the same norm weights. Global attention requires separate Q/K/V vectors and three norm tensors.

The output includes the three normalized vectors, raw Q/K/V and relative projections, sink and gate projections, and, for global layers, two dynamic ShortConv tap projections. This boundary ends before any ShortConv application, clipping, relative attention, output projection, residual, or KV/history update. It does not run AttnRes, controllers, or a model visit. It checks all descriptors and finite caller inputs before weight reads, reads one complete F32 norm or packed F32/BF16/Q8_ROW matrix at a time (at most 28,311,552 packed bytes), and returns no partial output on any read or numeric error. The logical span bound applies at the supplied reader, not to its buffering or prefetching.

`exact_native_attention_projections_match_tagged_scalar_cpu` uses `INKLING_NATIVE_METADATA` and `INKLING_NATIVE_ATTENTION_PROJECTIONS`. SQ-10 physical layer 0 exercises local shared and split controlled inputs with Q8_ROW matrix and F32 norm/sink; split is an artificial boundary input at layer 0, not a claim that the model visits layer 0 with controllers. SQv2-20 physical layer 5 exercises global split inputs with BF16 matrices and F32 norm, sink and global tap projections. Across both packs, the gate checks 62,176 F32 bits against the original tagged scalar CPU projection block, every logical read span, a last-matrix I/O failure with no result, and successful same-reader retry. The two exact provider replays agree across 18 source spans comprising 60,380,672 bytes per replay. This is not the separate linked GGUF layer-5 precision investigation and is not evidence of native history math, full-model loading, device execution, or generation.

## Causal attention preparation before cache, scalar CPU

`start_native_scalar_precache(layer, first_position)` starts one zero-history K/V ShortConv session on a physical layer and on its bound reader. `first_position` sets the absolute position for log scaling and does not restore prior state. It checks the native clip, log-scale and no-gamma V RMS profile, then reads two checked static tap tensors and the Q/R scale tensors. Local layers use `[channel, 1, 4]` static taps. Global layers transpose and reverse `[4, channel]` taps and consume per-head K/V dynamic taps from the projection stage.

Each `step(inputs)` evaluates the earlier scalar projections, applies K/V ShortConv with three BF16 lags, Q/K/R L2 clipping and V RMS without gamma. Global Q/R apply tagged position scaling after clipping; local Q/R do not. Sink and gate pass through unchanged. It returns the prepared values before any KV storage rounding, paging, relative bias or attention. It commits both lag buffers and the next position only after all work succeeds; earlier accepted state is unchanged on failure. This session does not map virtual visits or slots, load previous tokens, or manage cache pages.

The exact provider gate combines SQ-10 local layer 0 and SQv2-20 global layer 5 with the earlier controlled projection inputs. Two zero-history sessions per layer test five consecutive positions at origins 0 and 16,383, including non-unit global scaling, for 151,060 F32 phase bits and 122,880 BF16 lag bits against the tagged scalar C++ path. It checks exact logical requests and verifies an injected last-projection I/O error preserves both histories and position, then retries the same session. The new static tensors contribute eight source ranges and 93,184 bytes per paired replay; the earlier projection tensors remain separately verified. A nonzero starting offset with zero history is a controlled test, not a long-context inference claim. The separate GGUF precision hold is unchanged.

## Paged scalar FP16 K/V storage

`NativeScalarFp16Kv` is an empty, single-visit cache with an explicit maximum position count. Each `append` validates, narrows and commits a pair of finite 1,024-lane K/V vectors at the next consecutive absolute position. It uses the tagged native CPU FP16 bit conversion, not a substitute ties-even rounding routine. Invalid dimensions, non-finite input or rounded infinity, and an exhausted context limit leave the cursor and rows unchanged. `stored_bits` exposes checked FP16 storage rows; `load` widens them to F32 for attention. Pages allocate lazily in 64-position units, with 4 KiB of payload per position and 256 KiB per complete page. A local stream tops out at 4 MiB; a global stream at the full declared bound can use 4 GiB, before allocator and index overhead. A context cap is not a host memory budget. Serving must budget across visits and slots before using this cache.

`NativeScalarKvMode::Local` uses the tagged 1,024-position ring, bounds visible data to the latest accepted positions, and rejects expired or future absolute reads. Global mode retains all accepted positions within the declared bound. The independent `exact_native_fp16_kv_matches_tagged_page_and_codec_bits` gate compares 28,672 stored 16-bit values and 28,672 widened F32 bit patterns against the unchanged tagged `SlotKvPages` class. Controlled rows cover halfway cases, subnormals, signed zero, page boundaries 63/64, local wrap at 1,024, and global retention at position zero. It also checks a rejected append preserves the local slot that would have been overwritten. This slice does not connect cache to a graph, assign visits/slots, perform attention, or implement FP8/K8V8/K8V4.

## Relative-position bias and sink-normalized GQA, scalar CPU

`load_native_scalar_gqa(physical_layer)` checks the native text profile and reads only the exact F32 `[16, 1024]` relative-position projection. The loaded evaluator accepts the latest position of a matching local or global FP16 cache and one token's prepared Q, relative, sink and gate vectors. The caller must establish visit correspondence; evaluation does not mutate or append to the cache. Per head, it projects relative bias, uses the tagged no-bias sentinel at distance 1,024 and beyond, and runs the tagged scalar dot, online softmax with a sink, and gate. The returned attention ends before O projection, ShortConv and residual. The returned bias table is ordered by query head and saturated distance, with unused distances left zero.

The controlled gate uses the exact relative projection from SQ-10 L0 and SQv2-20 L5 plus synthetic cache rows. It checks 166,032 F32 bits at positions 0, 64 and 1,026 against the tagged scalar CPU block, including local eviction, global retention and the distance overflow sentinel. Each paired provider replay uses two spans, 131,072 bytes total. It does not show native graph or generation parity, device acceptance, or any mode other than the tagged CPU FP16 cache. Held GGUF numerical rules remain unchanged.

Full native loading and weight integrity, remaining quantized codecs, graph-integrated expert execution, text/vision inference, DFlash, device acceptance, and the separate linked GGUF repeated-visit numerical gate remain open.

## Native scalar post-attention tail

`start_native_scalar_attention_tail(physical_layer, first_position)` starts one isolated visit with three zero BF16 lags per channel. It requires the tagged attention profile and a six-layer attention-residual block. It checks both the dense O matrix and F32 static ShortConv descriptors before reading the taps. `step(attention, residual)` accepts finite caller vectors of 3,072 and 2,304 values and produces the O projection, the static four-tap ShortConv output and the next current residual. At a block's first layer it also returns the prior residual for the caller to save; otherwise it adds the prior residual to the ShortConv output. A failure leaves the cursor and BF16 lags unchanged. The tail does not run or update the KV cache, apply attention-residual mixing, or maintain a graph's saved residual list. A nonzero starting position does not restore prior history.

Each visit holds 13,824 lag bytes and 36,864 static tap bytes before allocation overhead. An O read can temporarily require up to 28,311,552 packed bytes in the supported F32 layout. These are logical read and buffer limits, not an aggregate budget across visits or slots. Controlled tagged scalar replays cover Q8_ROW at SQ-10 physical layer 0 and BF16 at SQv2-20 physical layer 5; they do not establish full-model or device parity.

## Native scalar depth-residual mixing

`native_scalar_attention_depth` and `native_scalar_mlp_depth` read the tagged F32 depth query for a physical layer and mix RMS-normalized versions of the caller's saved blocks and current residual. The caller supplies saved blocks in order, with at most eight such blocks, a conservative limit from total block starts in the tagged 48-visit text schedule. The tagged graph resets its saved list on later core passes and does not keep all eight simultaneously. Attention at layer zero is an exact no-read bypass. Other local attention layers return one shared vector, global layers return separate Q/K/V vectors, and the MLP boundary returns one vector. The calls do not change caller state, allocate model slots, apply a loop controller or run input RMS. Pinned SQ-10 and SQv2-20 range replays compare the isolated scalar operation before any full-model or device work.

## Native rank-64 loop controller

`load_native_scalar_loop_controller(physical_layer, kind)` supports the tagged fixed three-pass text core, physical layers 6 through 17, and one of attention, key, value or MLP. It checks all three descriptors before reading exact F32 down, gain and forget matrices. One loaded family holds 2,359,296 bytes of F32 weights before overhead; an individual read can require up to 1,179,648 temporary bytes. `eval(current, message)` borrows two finite 2,304-element caller vectors, uses RMS-normalized values for the low-rank projection, and interpolates the original values without changing inputs or evaluator state. The caller chooses the visit, supplies the prior-pass message, and bypasses the controller where tagged execution does not use it. SQ-10 L6 and SQv2-20 L11 controlled replay covers all four families, not actual hidden states, visit execution or device parity.

## Native cross-pass messages and pre-head depth

`native_scalar_core_messages` takes a previous core pass's one surviving interior saved block and its final residual. It reads two F32 row pairs for the physical layer from the cross-pass query matrices and returns separate attention, K, V and MLP messages in tagged order. It does not choose a pass or restore its prelude. `native_scalar_pre_head_depth` accepts the four surviving saved blocks in order and the final current residual, then reads the F32 output query and applies the tagged depth mix. Its result precedes output RMS: pass it directly to the native text head, which owns that norm. Both calls leave caller state unchanged, and their controlled SQ-10 and SQv2-20 checks are not a full-model run.

## Staged FP16 row for scalar GQA

`prepare_append` rounds and validates a single K/V row without publishing cache state. Sparse and reserved-local drafts do not allocate a page; a staged-global draft allocates a private page on first use. The preview includes the pending row and the exact future local eviction range. `eval_staged` runs the same scalar GQA evaluator against that preview. Dropping it leaves the accepted cursor, ring and pages unchanged; `commit` publishes the prepared row. Immediate `append` still performs the prepare and commit together. The exclusive borrow keeps one pending row tied to its own visit cache, and the preview holds 4 KiB of row bits. A sparse-cache commit can allocate a 256 KiB page; reserved local commits reuse existing pages and opted-in global commits move a page already prepared in the draft when one is needed. None is an aggregate or allocator transaction. This is not a full token transaction: ShortConv, other visits, output and host budgeting remain separate.

## Staged ShortConv lag updates

The native pre-cache, attention tail and MLP sessions can `prepare` a position, exposing the same output as `step` without accepting its lag update. Dropping the stage preserves the accepted lags and any session cursor. `commit` shifts the validated BF16 lags and returns the output; `step` is the same prepare and commit together. The preview borrows its operator's own session, not a shared token transaction. It does not remove the existing exclusive reader borrow or provide a model graph. The original tagged provider tests now compare accepted values after discarding and retrying an already-computed preview at a noninitial position, with the same lag bits and exact accounted weight spans.

## Reserved local FP16 K/V pages

The native scalar FP16 cache can opt into `with_reserved_local_payload(max_positions, max_payload_bytes)`. It validates the same position envelope as the sparse constructor and checks the logical byte budget before allocating. The reservation is `ceil(min(max_positions, 1024) / 64)` pages, each holding 256 KiB of K/V payload, up to 4 MiB per local stream. All pages are reserved during construction with checked allocation requests. Preparing or dropping a row still leaves accepted bits, visibility and the cursor unchanged. Committing a reserved row does not allocate a page, including at first use and wraparound. The original sparse constructor, global addressing and tagged FP16 arithmetic are unchanged. This byte cap covers only K/V page payload, not allocator overhead, weights, GQA scratch or a whole model session.

## First local layer-zero visit

`start_native_scalar_first_local_visit` composes one fixed native scalar physical-layer-zero visit with a caller-provided hidden input. It uses the local attention shared-input bypass, stages K/V ShortConv and the reserved FP16 cache row, evaluates GQA against the draft, and stages the attention tail. At the block start it retains the original residual, feeds that block and the tail's current vector into the MLP depth mix, and stages the MLP result. Dropping the complete draft, or returning an ordinary error while preparing it, leaves the accepted K/V, cursor and all four ShortConv lag bands unchanged. Commit publishes already-checked data without deferred cache page allocation. Weight reads and scratch allocations occur during prepare; this is not a whole-session budget or an allocator transaction.

The SQ10 reference uses two controlled consecutive positions with exact tagged scalar CPU operations and separately acquired static spans and selected expert bodies. It verifies last-expert I/O failure, full-draft drop and successful retry on one stream. This fixed visit does not assign slot/visit identities for the full model, schedule other physical layers or repeated passes, run the final head, or prove device/generation parity. Detached operator guards identify the opened reader instance, not the content of its model.

The fixed `start_native_scalar_two_local_prelude` wrapper threads the same retained residual from layer zero through local layer one's attention and MLP depth queries. It shares the same per-visit implementation with the existing first-visit wrapper, does not add a residual block at layer one, and validates the combined logical K/V cap before preparing either visit. Both independent visit drafts must finish before either commits. The SQ10 prefix oracle chains both visits at two controlled positions and checks all eight lag bands, K/V, rollback of both visits after a late L1 weight error or deliberate drop, then exact retry. No shared schedule, cross-pass controller, full token, model-level budget, or device result is implied.

`start_native_scalar_local_prelude` extends this fixed, native-only prefix to the five contiguous local physical layers 0 through 4. It checks the combined logical K/V payload cap before reading visit weights. Each subsequent stage receives the preceding draft's current vector and the original retained layer-zero residual. One pending prefix owns each visit's guards until they can all be committed. The SQ10 replay matches all five visits for two controlled positions; it checks all 20 lag bands, accepted K/V, a late final-L4 expert-body read fault, dropping a complete prefix, exact retry and 436 logical requests after metadata. Physical layer 5, any other source, and repeated/global scheduling are outside this cut.

## Global FP16 pages allocated in the draft

`with_staged_global_payload(max_positions, max_payload_bytes)` checks the full declared global context's logical page payload and allocates only the indexed page table at construction. Published absolute positions are not evicted. At the first row of a new page, prepare validates both K/V vectors and fallibly builds a private page. A dropped draft frees that page without publishing it and leaves both the read window and cursor untouched. Commit moves the prepared page into its table slot and copies the encoded row, without allocating a page. Drafts for an existing page only hold the new row. This opt-in mode does not reserve the full K/V payload up front and does not set a host-wide memory budget. The sparse default and reserved-local behavior remain available unchanged.

## Fixed six-visit mixed prelude

`start_native_scalar_mixed_prelude` adds only the tagged global physical layer five after the five local prelude visits. The sixth visit uses three attention-depth vectors, per-branch RMS, dynamic K/V ShortConv taps and the staged global FP16 cache. The retained residual block is still the one saved at layer zero. The cap combines rounded logical K/V payload for the five reserved local caches and the global context; the global cache only allocates pages when their first row is prepared. If any visit fails or the caller drops the complete draft, no visit publishes cache rows or lag history. This does not produce a full token or cover repeated core visits, the final head, or non-FP16 K/V modes.

## Fixed first core visit

`start_native_scalar_first_core_prefix` adds local physical layer six on pass zero to the fixed mixed prelude. At L6, attention mixes the L0 block with the incoming L5 output. The tail retains that L5 output as a second block and forwards its convolved output directly to the MLP residual boundary. MLP depth sees the two saved blocks in chronological order. The prefix stages all seven visits together and returns the two saved residual vectors and the L6 output after commit. The K/V cap covers the seven logical cache payloads, not host memory. This does not run another core layer, a controller, a repeat, or a full token.

## First core residual block

`start_native_scalar_first_core_block_prefix` continues from L6 through L11 on pass zero: local L7–L10 and global L11. All six core visits still use no controller. L7 through L11 consume the two retained blocks and the preceding draft's current. The global L11 uses split depth inputs, dynamic K/V taps and staged global FP16 cache pages. It does not save a third block. The combined cache cap covers ten local and two global logical payloads. All twelve visit drafts finish before publication; no repeat, next residual block, or full token is included.

## Fixed first core pass

`start_native_scalar_first_core_pass_prefix` continues through physical L17 on pass zero. L12 saves the incoming L11 output as a third block and passes its convolved output directly to the MLP boundary. Later visits in the block use all three retained blocks. L12–L16 are local and L17 is global. The combined logical cache cap covers fifteen reserved local and three staged global payloads, and all eighteen visits stage together. The result is the three ordered residual blocks and the L17 current. This does not reset the prelude, load controller families, run later core passes or coda, or finish a model token.

## Isolated first repeated native visit

`start_native_scalar_first_repeated_visit` starts an independent reserved-local L6 cache and lag stream. Each caller-supplied step uses the reset prelude (L0 retained block and L5 current) plus the prior pass's bank (L12 block and L17 current). The operator computes the four tagged feedback messages, applies separate attention/K/V controllers before local RMS and projection, and applies the MLP controller after its depth mix. The new L6 block is the reset current. This operator stages one visit only; it neither owns the reset/pass schedule nor changes the first pass's state or the GGUF adapter.

## Fixed native first repeat prefix

`start_native_scalar_first_repeat_prefix` stages the six prelude visits, all twelve pass-zero core visits, and the first repeated L6 with distinct cache and lag state. The reset uses the still-pending L0 block and L5 current; the bank uses the still-pending L12 block and L17 current. Commit publishes all nineteen checked visit states together. The prefix does not run the rest of either repeat or finish a model token, and it does not change the linked GGUF gate.

## Bounded native text requests on the shared runtime

With both `strata-native-index` and `inkling2-tokenizer`, `generate_native_scalar_text` accepts ordinary text through the pinned first-party tokenizer. `generate_native_scalar_ids` accepts already-framed token IDs. Both open a fresh scalar CPU session for the request and use the shared greedy loop for token selection, EOS handling and output/context limits. All prompt tokens except the last prepare and commit the body only; the last runs the vocabulary head and starts the shared decode loop. The K/V byte cap covers logical page payload, not total host memory.

Two pinned SQ10 requests verify this path: raw `!` yields IDs `[31274, 151056]` and decodes to `pip install`; input IDs `[0, 10]` yield `[16]` and the earlier prompt position does not read the head. The tests check the exact read sequence and no model reads for invalid requests, zero output budget or a saturated context. These are short CPU samples, not a native EOS-generation, long-context, chat formatting, sampling, device, or serving proof.


### Local native CPU command

With both features enabled, `native-text` reads a local `.strata` file and uses the existing native scalar CPU request loop. It takes the pack, the pinned first-party `tokenizer.json`, a raw nonempty prompt, a new-token limit, a positive context limit in tokens, and a cap on logical K/V page payload bytes:

```sh
cargo run --offline --locked --release --features strata-native-index,inkling2-tokenizer -- \
  native-text path/to/verified-inkling.strata path/to/tokenizer.json '!' 2 3 12582912
```

The tokenizer checks its pinned digest. The pack reader checks the format and supported profile, but does not hash every weight byte. Verify a complete pack separately and leave the file unchanged while the reader is open. The CLI does not download weights, add chat wrappers, fall back to another backend or start a server. Generated text goes to stdout on success; token count and stop reason, or an error, go to stderr. The K/V payload cap does not bound total RAM, allocator overhead, scratch buffers or file data.

The exact short CLI validation uses a test-only file restored from pinned SQ10 ranges for the two-token `!` request. It produces `pip install`, with two accepted IDs and `TokenLimit`. The fixture does not stand in for the full pack or for other prompts. This validation is separate from full-pack, long-context, device, sampling, streaming transport and throughput gates.

`native-text-stream` takes the same inputs and uses the same CPU request path. It writes and flushes each nonempty UTF-8 delta to stdout as the existing decoder produces it. A normal stop adds one final newline and reports token count and stop reason on stderr; the final stdout matches `native-text`. On a model or output error, already-written text can remain visible, the command exits unsuccessfully, and it does not print a success summary. A failed delta write stops the request before any further model reads. `native-text` waits until generation has succeeded before writing any text. No network transport, chat formatting or device selection is added.

### Optional file-backed static reads

`NativeTensorReader<File>::with_native_static_cache` opts a local immutable model reader into first-fit retention of exact raw read windows in the validated Section 1 descriptors for repeated physical layers 6-17. Passing zero disables it; `open` and the CLI still default to no cache. The byte cap is a raw payload limit up to 512 MiB; an independent entry limit bounds the metadata. The cache does not retain experts, embeddings, the vocabulary head or windows crossing indexed tensor boundaries. The reader does not retry a failed read as a success, and retains bytes only after an exact read succeeds. No eviction, prefetch, external cache file, or device placement is added.

A file must stay unchanged for the entire reader lifetime. Open a fresh reader after changing a model. A hit copies already-read bytes instead of advancing the underlying file cursor. Cache data is reader-local; a new request still gets its own decoder, K/V and lag state. The stats count hits and retained raw payload, not physical disk I/O, allocator overhead or total memory. An opt-in two-token controlled SQ10 check compares unretained and retained output, then aborts and restarts a request on the same cached reader. This is a controlled correctness gate, not a full-file, speed or memory benchmark.

### Scalar text K/V payload planning without a model read

`NativeScalarTextKvPlan::for_context(context)` reports the same minimum K/V
payload cap enforced by text body construction. It can run before opening a
model. It separates forty local visit caches reserved at construction from
eight global visit caches whose pages are allocated as needed. Each FP16
page holds 64 positions and 256 KiB of payload per visit. Local reservation
stops growing at 1,024 positions; the global ceiling follows the declared
context. Contexts 1 through 64 require a 12 MiB K/V payload cap, of which
10 MiB is reserved local payload. A valid plan does not mean a model is
available, that the host has enough memory, or that the declared context has
been tested. It does not count weights, page tables, other state, or scratch.

### Optional positioned file I/O on Unix

`NativeTensorReader::open_positioned(file)` uses absolute file offsets for
native metadata and weight reads. The input file must still stay immutable.
It does not move the original file cursor, including on a clone of the file
handle. The existing index validation, exact-read and range rules still
apply. There is no prefetch, background I/O, or new default, and the optional
static retention works with either file mode. This does not by itself
establish a speed or physical I/O improvement.

## Package reconciliation (2026-12-25)

This document predates, and is not described by, any OpenSpec change package.
It was checked against all 53 change directories under `openspec/changes/`; only
`openspec/changes/evidence-governance-addenda/findings-ledger.md` names it
(INK2-DOC-04). The nearest normative scopes do not own it: `product-core`
`artifact-lifecycle` binds checked ingest, one GGUF/native adapter contract and
transactional load, and `product-release` `expansion-qualification` requires a
separate native-container gate (index/shard identity and parity) in P6.2b. Both
are release-envelope obligations about a whole artifact; neither states the
index, reader, expert, cache or session requirements evidenced below. There is
no `inkling2-native-index` proposal, design, spec, tasks or traceability in the
package set, no requirement id for any claim here, and no disposition ledger
row for them. That absence is a GAP, not a proof.

| Claim area (sections above) | Evidence class | Basis |
| --- | --- | --- |
| Index frame, Sections 0 and 3 parsing, manifest and descriptor validation | measured | Tagged C++ reader against independently acquired exact ranges; the opt-in gate compares every directory and priority row (`INKLING_NATIVE_METADATA`). |
| Whole-file identity, publisher authentication and unread bytes | unverified | Digest checks cover the two copied metadata sections only; the reader does not hash Section 1 or Section 4 and authenticates no publisher. |
| Fixed-width Section 1 value windows | measured | Nine windows over four packs, 26,148 provider bytes and 8,373 decoded values against tagged C++ FP32 bits (`INKLING_NATIVE_VALUES`). |
| Q8_ROW text windows | measured | Six SQ-10/SQ-15 windows from twelve provider ranges, 3,806 products against tagged C++ bits (`INKLING_NATIVE_Q8_VALUES`). |
| Scalar SF4/MX8 and S2_K-S5_K expert rows and bodies | measured | Sampled accepted finite inputs and controlled vectors against the tagged scalar codecs; not SIMD dots and not devices. |
| Single expert, routed experts, MLP boundary, attention projections and pre-cache, GQA, attention tail, depth, loop controller, cross-pass messages | measured | Controlled caller vectors against the tagged scalar CPU paths; not live hidden states. |
| Paged FP16 K/V, staged rows, reserved local pages, staged global pages | measured | Stored and widened bits against the tagged `SlotKvPages` class; no graph connection. |
| Fixed local, mixed and core prefixes, first core pass and repeat prefixes (SQ10 controlled replay) | measured | Operator-level compositions over controlled inputs; no full-model, schedule or token proof. |
| Composed wrappers without their own replay | inspected | Operator-level compositions over controlled inputs; no full-model, schedule or token proof. |
| Token embedding, native head, text requests and `native-text` (two short pinned SQ10 requests) | measured | Short CPU samples, not EOS, long-context, chat, throughput or device proof. |
| CLI, streaming and file-backed cache controls | inspected | Short CPU samples, not EOS, long-context, chat, throughput or device proof. |
| Full native loading, weight integrity, vision inference, DFlash, device acceptance and the linked GGUF repeated-visit gate | unverified | Named open at the end of this document; no device run exists, so device rows are `NOT_RUN`. |

## Replaying the repeated-L6 capture gate

`scripts/check-inkling2-first-repeat.sh` runs exactly one ignored lib test,
`strata_native_index::first_local_visit::tests::first_repeated_native_l6_matches_tagged_conditioned_visit`.
The captures are external: neither the metadata sections nor the provider ranges
are shipped, and the test stays ignored so the default suite needs no model
bytes. Point the script at a root with this layout, or set the five individual
variables to existing capture folders:

```text
<root>/metadata/sq10/{header.json,header.bin,section0.bin,section3.bin}
<root>/first-repeat/{static-report.json,expert-report.json,precache.tsv,attention-to-depth.tsv,final.tsv,projection.tsv,ranges/}
<root>/first-local/attention-to-depth.tsv
<root>/first-global/final.tsv
<root>/first-core-pass/{L12/attention-to-depth.tsv,L17/final.tsv}
```

```sh
bash scripts/check-inkling2-first-repeat.sh /path/to/repeated-l6-captures
# or
INKLING_NATIVE_FIRST_REPEAT_ROOT=/path/to/repeated-l6-captures bash scripts/check-inkling2-first-repeat.sh
```

The script accepts pre-set `INKLING_NATIVE_METADATA`,
`INKLING_NATIVE_FIRST_REPEAT`, `INKLING_NATIVE_FIRST_LOCAL_VISIT`,
`INKLING_NATIVE_FIRST_GLOBAL_VISIT` and
`INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION`, preflights the layout, and
verifies every directly pinned SHA-256 in
`scripts/inkling2-first-repeat-captures.tsv` before Cargo starts; the test itself
stays the owner of those pins. Without captures it exits before Cargo with the
missing paths named.

The gate reports PASS only when the run prints exactly one running test, the
named test as `ok`, and `1 passed; 0 failed; 0 ignored; 0 measured` on the lib
harness count line. The filtered-out field is not pinned to zero: libtest always
reports the unselected remainder of the lib binary there (104 filtered out when
one of 105 is selected), so the trap is closed by the running and passed counts
instead. The test lives in the lib target, so selecting the
`strata_native_index` integration target — or passing a bare test name with
`--exact` — filters to zero tests and exits 0; that zero-test pass is the failure
this count check exists to catch. A non-skipped PASS still requires the external
capture set: the script neither synthesizes nor substitutes captured values.

The reconciliation still owed is a package that adopts this document — proposal,
design, delta with requirement ids, tasks and traceability — plus dispositions
for its requirements. Until that exists, the measured claims here are evidence
for the native scalar operator slices only, and its whole-model, device and
generation boundaries stay unverified.
