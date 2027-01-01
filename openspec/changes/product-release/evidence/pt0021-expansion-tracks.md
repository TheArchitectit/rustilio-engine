# PT-0021 evidence: independent expansion-track qualification registry

Recorded 2027-01-01. This record supports `product-release:product-release-02`
(slice `SL-0020`, phase `P6.2b`, tasks `TK-0091`..`TK-0095`). It is a CPU-side
contract implementation and fail-closed registry test record, not a real-asset
qualification, device measurement, driver action, or release signoff.

## Scope and implementation (TK-0091..TK-0095)

- `src/expansion_registry.rs` (`// spec: product-release-02`) — typed
  `ExpansionRegistry`, `ExpansionTrack` (seven independent tracks),
  `BeyondMemoryCandidate` (`FlashNext`, `DeepSeek`), tri-state
  `GateDisposition` (`Pass`, `Fail`, `NotRun` with required blocker, owner, and
  expiry; workflow `BLOCKED` maps to `NotRun`), `EvidenceRecord`, `TrackEntry`,
  fail-closed `RegistryError`, and Markdown ledger renderer.
- `src/expansion_registry/proofs.rs` (`// spec: product-release-02`) — O-REV-4
  `EvidenceClass` (`Measured`, `Inspected`, `Inferred`, `Unverified`),
  `AssetIdentity`, `ContainerFormat`, `SidecarCoupling`, and track-specific
  proof validators:
  - `NativeContainer` (TK-0091): index and shard digests plus parity tolerance;
    `ContainerFormat::Gguf` is rejected fail-closed (`GgufCannotSatisfyNative`).
  - `VisionEmbeddingParity` (TK-0092): header-coupled projector, separate
    projector memory budget, complete vision tower (partial tower refused with
    `PartialVisionTower`), embedding tolerance, and reference token match.
  - `SpeculativeVerifierDifferential` (TK-0093): header-coupled sidecar only
    (proximity pairing refused with `ProximityPairingRefused`), verified
    differential with unchanged target output and tool events, and fail-closed
    refusal if acceptance rate is offered as quality (`AcceptanceIsNotQuality`).
  - `ProductSurfaces`, `MultiDevice`, and `BeyondMemoryAdmission` (TK-0094):
    separate admission tracks for `FlashNext` (~94 GB, 10/512) and `DeepSeek`
    (116.84 GB, 6/384); partial shard sets such as the 2/5 DeepSeek set are
    rejected fail-closed (`PartialShardSet`); downloads are prohibited
    (`DownloadProhibited`); device-inference tracks require measured P5 cell
    evidence per O-REV-1 (`MissingP5DeviceEvidence`).
- `src/expansion_registry/error.rs` (`// spec: product-release-02`) — typed
  fail-closed `RegistryError` variants and `Display`/`Error` implementations.
- `src/lib.rs` — exports `pub mod expansion_registry;`.
- `tests/expansion_registry.rs` (`// spec: product-release-02`) — integration
  tests proving independent track pass isolation, rejection and revert to
  `NOT_RUN` for bundled, cross-track, inherited, and portfolio-wide claims,
  GGUF-cannot-satisfy-native refusal, partial vision tower and shared-budget
  refusal, speculative acceptance-is-not-quality and proximity-pairing refusal,
  separate Flash-Next vs DeepSeek admission, partial 2/5 DeepSeek shard
  rejection, download prohibition, non-measured evidence refusal, and
  seven-row ledger rendering.

## Qualification ledger (TK-0095)

Every real-asset expansion track below is unobserved at this head and stays
`NOT_RUN` with an explicit blocker, owner role, and expiry. No pass is bundled,
inherited, or cross-credited from another track or from synthetic contract
tests.

| Track | Asset | Gate | Blocker | Owner | Expiry | Status |
| --- | --- | --- | --- | --- | --- | --- |
| `native-container` | Inkling-2-Mini native pack (19.37 GB; GGUF excluded) | TK-0091 native index/shard identity and parity | Unobserved: no measured native-pack index/shard parity run recorded; GGUF pass cannot satisfy this gate | `qualification-lead/container-owner` | `2027-03-01` | `NOT_RUN` |
| `vision-embedding-parity` | Header-coupled vision projector (complete tower) | TK-0092 projector embeddings/tokens vs reference, separate budget | Unobserved: no measured projector embedding/token parity run or separate projector budget measurement recorded; partial tower refused | `qualification-lead/vision-owner` | `2027-03-01` | `NOT_RUN` |
| `speculative-verifier-differential` | Header-coupled drafter sidecar | TK-0093 target output and tool events unchanged | Unobserved: no measured verifier-only differential run recorded; acceptance rate is not quality and proximity pairing is refused | `qualification-lead/speculative-owner` | `2027-03-01` | `NOT_RUN` |
| `product-surfaces` | Product operator and serving surfaces | TK-0094 independent product surface gate | Unobserved: no measured end-to-end surface qualification cell recorded; device inference claims require measured P5 (O-REV-1) | `qualification-lead/surface-owner` | `2027-03-01` | `NOT_RUN` |
| `multi-device` | Multi-device split and rollback target (>= 2 GPUs) | TK-0094 multi-device split plan and rollback | Unobserved: no measured multi-device split/rollback cell or measured P5 device evidence recorded (O-REV-1) | `qualification-lead/multi-device-owner` | `2027-03-01` | `NOT_RUN` |
| `beyond-memory:flash-next` | Flash-Next (~94 GB, 10/512, complete 3-shard set; no download) | TK-0094 separate Flash-Next beyond-memory admission | Unobserved: no measured Flash-Next admission or fail-before-allocation cell recorded; no download permitted | `qualification-lead/residency-owner` | `2027-03-01` | `NOT_RUN` |
| `beyond-memory:deepseek` | DeepSeek (116.84 GB, 6/384, complete 3-shard set; partial 2/5 set rejected; no download) | TK-0094 separate DeepSeek beyond-memory admission | Unobserved: no measured DeepSeek admission cell recorded; `engram_embd` companion pairing unproven and partial 2/5 shard set rejected | `qualification-lead/residency-owner` | `2027-03-01` | `NOT_RUN` |

## Gate verification (measured)

All checks below ran on the CPU-only build cell before commit (`measured`):

- Line counts (`wc -l`, every new/modified `.rs` strictly below the 500-line
  default cap and `src/lib.rs` 600-line cap in `.guardrails/scope.json`):
  - `src/lib.rs`: 178 lines
  - `src/expansion_registry.rs`: 439 lines
  - `src/expansion_registry/proofs.rs`: 339 lines
  - `src/expansion_registry/error.rs`: 110 lines
  - `tests/expansion_registry.rs`: 444 lines
- `cargo fmt --all -- --check`: PASS (`measured`).
- `cargo test --locked --test expansion_registry`: 8 passed, 0 failed (`measured`).
- `cargo test --locked -q`: 391 passed, 0 failed, 1 ignored (`measured`).
- `cargo test --locked --all-features -q`: 713 passed, 0 failed, 141 ignored (`measured`).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS (`measured`).
- `cargo build --locked --release --all-features`: PASS (`measured`).
- `for f in bigram residual contextual; do cargo run --locked -- run cpu "$f"; done`:
  PASS (`bigram` tokens `[1, 2]` `stop=Eos`, `residual` tokens `[2, 1]` `stop=Eos`,
  `contextual` tokens `[1]` `stop=Eos`; `measured`).
- `python3.11 -B scripts/check-openspec-sync.py --repo .`: OK — 22 checked (`measured`).
- `python3.11 -B scripts/slice_partitions.py --registry-ref HEAD check`:
  reports 1 pre-existing unrelated remote-ledger finding on `PT-0049`
  (`claimed scope changed during a live claim`); zero findings on `PT-0021` (`measured`).
- `python3.11 -B tests/test_prevention.py`: PASS (`rows=10 named_tests=10 registry=AIGGP append_only=clean`; `measured`).
- `python3.11 -B tests/test_topology_hygiene.py`: PASS (11/11 tests OK; `measured`).
- `tests/gen_floors.py`: PASS (20/20 Python suites OK against floors; `measured`).
- `scripts/check-nvdriver.py` (with clean `NVDRIVER_SOURCE`): PASS (`measured`).

## Governance and safety bounds

- **D-REV-1 (sanitized tracked text):** no hostnames, usernames, personal paths,
  IP addresses, or local store paths appear in this note, the code, or the
  tests (`inspected`).
- **D-REV-2 (fail-closed test fixtures):** `tests/expansion_registry.rs` uses
  synthetic in-memory contract fixtures only to verify registry state-machine
  isolation and fail-closed refusals; no real model parity, quality,
  throughput, device, or release claim rests on any fixture (`inspected`).
- **O-REV-4 (evidence vocabulary):** all evidence statements use only
  `measured`, `inspected`, `inferred`, or `unverified`; `NOT_RUN` is used
  solely as a gate disposition (`inspected`).
- **Safety bounds:** no model weights were read, no download was performed, no
  GPU/driver/service action was taken, and no `tasks.md` checkboxes were ticked
  (`inspected`).
