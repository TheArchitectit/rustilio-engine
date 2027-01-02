# Requirement → slice map

**Generated-by:** hand-reviewed planning data, not a build artifact. The
`scripts/slices-tracker.py` generator parses the table below; it is the single
source of truth for which slice owns each requirement id. It does not restate or
alter requirement text — the ids are the `<!-- id: -->` markers in the capability
specs, and the text stays there.

**What this records.** The product specs are package-shaped: one `change` package
(`product-core`, `product-measurement`, …) holds the requirements of two or more
numbered slices. This table re-cuts each package along the slice it is claimed
and executed by, so a claim is a self-contained unit (its own requirements, its
own tasks, its own acceptance rows). A requirement that serves two slices is
owned by the sub-sprint whose deliverable implements it; the `Shared with`
column names the other slice, and no requirement id or text is changed.

**Bound / total in the tracker.** For a slice, `bound` is the number of
requirement ids this table assigns to it and `total` is the number of those
tracked ids in its change package. A value like `3/15` means the slice owns 3 of
the 15 requirements in its package; `15/15` would mean one slice owns the whole
package (the shape this revision removes). For a change package the total counts
only the ids assigned in this table. For example, `qwen36-local-chat-api`
tracks -04 through -06 while the first three IDs are outside the runtime ledger.

## Ownership table

| Requirement id | Capability spec | Owning slice | Shared with / notes |
| --- | --- | --- | --- |
| product-evidence-08 | baseline-ledger | SL-0001 | Baseline ledger pin and immutable-tree provenance |
| product-evidence-01 | baseline-ledger | SL-0001 | One evidence class per reference |
| product-evidence-02 | baseline-ledger | SL-0001 | Repo-relative paths only |
| product-evidence-09 | baseline-ledger | SL-0002 | Manifest + workload contracts identity and coverage |
| product-evidence-03 | baseline-ledger | SL-0002 | Contracts declare targets and sample count before results |
| product-evidence-04 | baseline-ledger | SL-0002 | Single sample or bare header is not performance evidence |
| product-evidence-10 | gate-integrity | SL-0003 | Tri-state gate with scoped ownership and captured evidence |
| product-evidence-05 | gate-integrity | SL-0003 | A NOT_RUN row is blocked or placeholder, never a pass |
| product-evidence-06 | gate-integrity | SL-0003 | A PASS records the evidence its gate type produces |
| product-evidence-07 | gate-integrity | SL-0003 | A FAIL retains its evidence and a diagnosis |
| product-evidence-11 | gate-integrity | SL-0003 | Gate evidence reproducible and never weakened; shared with SL-0004 |
| product-evidence-14 | gate-integrity | SL-0003 | Gate rests on real behavior, never a double; shared with SL-0004 |
| product-evidence-12 | gate-integrity | SL-0004 | Safety and support-claim bounds recorded before execution |
| product-evidence-13 | gate-integrity | SL-0004 | A support claim names the exact tested cell |
| product-evidence-15 | gate-integrity | SL-0004 | Definition of done counts tracked gate inputs only |
| product-core-02 | artifact-lifecycle | SL-0005 | Checked ingest and stable artifact identity |
| product-core-03 | artifact-lifecycle | SL-0005 | Shard joins and tensor-level type truth |
| product-core-04 | artifact-lifecycle | SL-0005 | One adapter contract and transactional load |
| product-core-05 | artifact-lifecycle | SL-0005 | Absent component tables are declared dependencies |
| product-core-06 | graph-state | SL-0006 | Immutable prepared graph and request-owned state |
| product-core-07 | graph-state | SL-0006 | Explicit operator capability matching |
| product-core-08 | graph-state | SL-0006 | Independent CPU oracle over two owned graphs |
| product-core-01 | graph-state | SL-0006 | One runtime and session contract executes two graphs |
| product-loopback-04 | text-contract | SL-0007 | Pack-scoped text, stop and reasoning contract |
| product-loopback-05 | text-contract | SL-0007 | Structured tool dialect and malformed input |
| product-loopback-06 | text-contract | SL-0007 | Differential JSON and SSE semantics |
| product-loopback-07 | text-contract | SL-0007 | Declared API and client limits |
| product-loopback-01 | request-lifecycle | SL-0008 | One terminal outcome per request |
| product-loopback-02 | request-lifecycle | SL-0008 | Isolated per-session state |
| product-loopback-03 | request-lifecycle | SL-0008 | Bounded admission and backpressure |
| product-loopback-08 | request-lifecycle | SL-0008 | Host exposure is explicit, authenticated and bounded |
| product-measurement-01 | matched-benchmark | SL-0009 | Measurement cells declared before execution |
| product-measurement-06 | matched-benchmark | SL-0009 | Cold/warm defined by recorded page-cache inspection |
| product-measurement-07 | matched-benchmark | SL-0009 | Cold/warm resolved from the inspection |
| product-measurement-09 | matched-benchmark | SL-0009 | Sample-count floor declared before the run |
| product-measurement-10 | matched-benchmark | SL-0009 | Baseline is a reproduced same-cell measurement |
| product-measurement-02 | matched-benchmark | SL-0010 | Reported performance and quality distribution-aware |
| product-measurement-05 | matched-benchmark | SL-0010 | A token-cap stop invalidates quality and decode claims |
| product-measurement-08 | matched-benchmark | SL-0010 | Undocumentable page state is unknown and excluded |
| product-measurement-03 | resource-accounting | SL-0011 | Tier budgets close before allocation |
| product-measurement-11 | resource-accounting | SL-0011 | Demand and weights term are physical resident bytes |
| product-measurement-12 | resource-accounting | SL-0011 | Usable capacity is observed, not nameplate |
| product-measurement-04 | resource-accounting | SL-0012 | Accounting separates physical occupancy from logical demand |
| product-measurement-13 | resource-accounting | SL-0012 | Occupancy counts every live allocation in its pool |
| product-efficiency-01 | packed-operators | SL-0013 | Packed tensors addressed by checked physical ranges |
| product-efficiency-02 | packed-operators | SL-0013 | Each packed operator matches its declared quantization |
| product-efficiency-03 | packed-operators | SL-0013 | Operator scratch is bounded and declared |
| product-efficiency-04 | residency-policy | SL-0014 | Tier placement is a plan, not a label |
| product-efficiency-05 | residency-policy | SL-0014 | Route locality is traceable to counters |
| product-efficiency-06 | residency-policy | SL-0014 | Cancellation and spill are visible and reversible |
| product-efficiency-07 | residency-policy | SL-0014 | Row gathers resolve checked rows without whole-table promotion |
| product-efficiency-08 | residency-policy | SL-0014 | A virtual mapping is not evidence of residency or I/O |
| product-efficiency-09 | residency-policy | SL-0014 | Gather rows match an independent reference |
| product-efficiency-10 | residency-policy | SL-0014 | Access traces separate logical from physical amplification |
| product-efficiency-11 | residency-policy | SL-0014 | IO amplification is physical over distinct useful bytes |
| product-efficiency-12 | residency-policy | SL-0014 | Expert banks and row tables use separate policies |
| product-accelerator-09 | accelerated-inference | SL-0017 | Backends explicitly selected, each qualified on its own cell |
| product-accelerator-01 | accelerated-inference | SL-0017 | Each backend qualified with no substitute |
| product-accelerator-11 | accelerated-inference | SL-0017 | Accelerator transfer measured for each cell |
| product-accelerator-12 | accelerated-inference | SL-0017 | Multi-device split requires plan and rollback |
| product-accelerator-10 | accelerated-inference | SL-0016 | Real-model device parity precedes an acceleration claim |
| product-accelerator-02 | accelerated-inference | SL-0016 | Device parity judged within a predeclared tolerance |
| product-accelerator-03 | accelerated-inference | SL-0016 | File-header metadata is not proof of completeness |
| product-accelerator-04 | accelerated-inference | SL-0016 | Device-parity gate results use the tri-state vocabulary |
| product-accelerator-13 | accelerated-inference | SL-0016 | Gate dispositions and model-status notes stay separate |
| product-accelerator-14 | device-qualification | SL-0015 | Qualification follows recorded safety approval on a stock driver |
| product-accelerator-05 | device-qualification | SL-0015 | Device execution stays single-GPU inside a VFIO-only guest |
| product-accelerator-06 | device-qualification | SL-0015 | The stock fixture gate passes before any model step |
| product-accelerator-15 | device-qualification | SL-0015 | Every qualification cell records device and environment identity |
| product-accelerator-16 | device-qualification | SL-0015 | The alternate kernel driver requires its own approval and cell |
| product-accelerator-17 | device-qualification | SL-0015 | Every P5 qualification requires a same-cell alternate-driver pass |
| product-accelerator-07 | device-qualification | SL-0015 | The two driver arms never cross-credit |
| product-accelerator-08 | device-qualification | SL-0015 | Alternate-driver execution is self-authorized work the AI runs on the named cell |
| product-release-04 | release-readiness | SL-0018 | Daily-use release needs a complete model and measured envelope |
| product-release-05 | release-readiness | SL-0018 | Quality, tool and error gates are observed, not inferred |
| product-release-06 | release-readiness | SL-0018 | Sustained performance measured against declared baselines |
| product-release-07 | release-readiness | SL-0018 | Packaging and operator controls tested as shipped |
| product-release-01 | expansion-qualification | SL-0019 | Second graph qualifies through the same runtime |
| product-release-03 | expansion-qualification | SL-0019 | Sidecars and partial assets fail closed; shared with SL-0020 |
| product-release-02 | expansion-qualification | SL-0020 | Expansion tracks are gated independently |
| minicpm5-packed-moe-01 | minicpm5-packed-moe | SL-0021 | Bounded MiniCPM5 GGUF indexing |
| minicpm5-packed-moe-02 | minicpm5-packed-moe | SL-0021 | Checked MiniCPM5 routed expert transform |
| qwen36-local-chat-api-04 | local-chat-api | SL-0022 | List the running model; executed by PT-0023 |
| minicpm5-packed-moe-03 | minicpm5-packed-moe | SL-0023 | Serve the MiniCPM5 graph; executed by PT-0024 |
| qwen36-local-chat-api-05 | local-chat-api | SL-0024 | Context-bounded request and response budgets; executed by PT-0025 |
| qwen36-local-chat-api-06 | local-chat-api | SL-0024 | Responsive control routes during inference; executed by PT-0025 |
| product-accelerator-18 | accelerated-inference | SL-0025 | Batched prefill for the served dense graph; executed by PT-0026 |
| product-accelerator-19 | accelerated-inference | SL-0026 | Batched-prefill device kernels: full-tile Q6_K reads, pooled CUDA scratch and deterministic on-device Q8_K quantization; executed by PT-0027 |
| validator-conformance-corrections-01 | validator-conformance | SL-0027 | Structural validation of two existing statements, not their runtime behavior |

## Coverage check

The seven product packages account for 15 + 8 + 8 + 13 + 12 + 19 + 7 = 82
requirements. The tracker counts only mapped IDs. The original Qwen API
requirements -01 through -03 have no runtime owner in this table. PT-0028
references `qwen36-local-chat-api-02` and `product-loopback-08` as structural
edit targets, not as new ownership. PT-0006 retains `product-loopback-08`.
| product-evidence-16 | gate-integrity | SL-0028 | Live-lane test governance; carried by PT-0029 |
| product-evidence-17 | gate-integrity | SL-0029 | Repeated-L6 capture runner; carried by PT-0030 |
| product-efficiency-13 | residency-policy | SL-0030 | Tier plan enforcement; carried by PT-0031 |
| product-accelerator-20 | accelerated-inference | SL-0031 | Served prefill is measurable with counters and a reference arm; carried by PT-0032 |
| product-accelerator-21 | accelerated-inference | SL-0032 | A second graph runs the all-expert Bienenelfe layout on the device; carried by PT-0033 |
| minicpm5-packed-moe-04 | minicpm5-packed-moe | SL-0033 | A MiniCPM5 layer is read at the quantization type its tensors store; carried by PT-0034 |
| product-evidence-18 | gate-integrity | SL-0034 | Work is pushed before any check runs; carried by PT-0035 |
| product-evidence-19 | gate-integrity | SL-0035 | Every gate is accounted for and every dependency rule has a stated reason; carried by PT-0036 |
| product-evidence-20 | gate-integrity | SL-0036 | Pinned dependencies with known advisories are upgraded and the rest stay visible; carried by PT-0037 |
| product-evidence-21 | gate-integrity | SL-0037 | Model licence records name the licence and the use decision; carried by PT-0038 |
| product-release-08 | release-readiness | SL-0038 | The engine installs as a versioned binary with one managed service; carried by PT-0039 |
| product-core-09 | graph-state | SL-0039 | The engine is split into a base crate and three leaf crates with no behavior change; carried by PT-0040 |
| product-evidence-22 | gate-integrity | SL-0040 | Claims are short leases with a 24-hour stale threshold and an audited lead override; carried by PT-0041 |
| product-evidence-23 | gate-integrity | SL-0041 | Claim eligibility does not depend on other work; carried by PT-0042 |
| product-accelerator-22 | accelerated-inference | SL-0042 | Served inference performance improves on the measured laptop cell; carried by PT-0043 |
| product-release-09 | release-readiness | SL-0043 | The loopback settings surface is complete, validated and persistent; carried by PT-0044 |
| product-efficiency-14 | residency-policy | SL-0044 | RAM and SSD tiers serve the resident path with measured locality; carried by PT-0045 |
| product-efficiency-15 | residency-policy | SL-0045 | Per-tensor placement feeds the RAM and SSD tiers; carried by PT-0046 |
| product-efficiency-16 | residency-policy | SL-0046 | Every served model reads through the tiered cache; carried by PT-0047 |
| product-efficiency-17 | residency-policy | SL-0047 | Cache attribution and read-ahead stay measured and bounded; carried by PT-0048 |

| product-accelerator-23 | accelerated-inference | SL-0048 | A quantizing engine path is judged under a declared engine-parity class; carried by PT-0049 |
| minicpm5-packed-moe-05 | minicpm5-packed-moe | SL-0049 | A MiniCPM5 served row names the backend it ran and the operators it placed; carried by PT-0050 |
