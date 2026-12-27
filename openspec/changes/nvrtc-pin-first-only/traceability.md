# Traceability

The requirements of this delta are `nvrtc-sel-01` (modified, multi-generation
compilation scoped to the no-pin case) and `nvrtc-sel-02` (modified, explicit
override becomes first-only) in
[`specs/nvrtc-generation-selection/spec.md`](specs/nvrtc-generation-selection/spec.md), placed under the owning capability so no id exists in two capability directories. This package adds no new id. Every
row in [`tasks.md`](tasks.md) is unchecked and no requirement is verified. The
disposition column is the current state; the evidence class is the class the
row would need to close, and no row is closed by plan text.

| Requirement | Task rows | Evidence class needed | Disposition |
| --- | --- | --- | --- |
| nvrtc-sel-01 multi-generation compilation, no-pin scope | `select` unpinned branch; `unpinned_select_tries_the_next_candidate_after_a_failure` | measured (`cargo test --locked --features cuda`); compile-failure ordering only, the driver-acceptance half is `NOT_RUN` | open |
| nvrtc-sel-02 explicit override, first-only in both paths | runtime `select` branch; seam attempt list from `pinned`; pinned refusal | measured (`cargo test --locked --features cuda`) | open |
| nvrtc-sel-02 pinned-failure scenario | pinned refusal row; `pinned_select_attempts_only_the_pin` | measured (offline seam test) | open |
| nvrtc-sel-02 unpinned-iteration scenario | `unpinned_select_tries_the_next_candidate_after_a_failure` | measured (offline seam test); compile-failure ordering only | open |

The exit is implemented on code at this commit, but no disposition changes: a
row closes only on its measured evidence, and builds-paused leaves every
cargo-driven proof `NOT_RUN`.

## Source map

- **Runtime branch:** `select` (`src/nvrtc_compat/mod.rs:241-270`) tests
  `override_path()` (`src/nvrtc_compat/discovery.rs:60`) before any discovery
  call and passes `std::slice::from_ref(&pin)` with `pinned: Some(&pin)`.
- **Seam:** `select_from` (`src/nvrtc_compat/mod.rs:279-314`) takes the attempt
  list from the `pinned` argument under `pinned: Some`, never from the caller's
  slice, so no caller ordering can bypass or advance past the pin.
- **Refusal:** `pinned_refusal` (`src/nvrtc_compat/mod.rs:319-324`) names the
  pin, the retained blocker and the skipped discovery. Unpinned
  `no_usable_ptx` (`:329`) and the empty-attempt refusal (`:291-295`) are
  byte-identical to before.
- **Doc alignment:** module doc (`src/nvrtc_compat/mod.rs:11-14`), `select` doc
  (`:228-240`), runtime call-site comment (`src/cuda.rs:106-112`).
- **Tests:** `src/nvrtc_compat/pin_policy_tests.rs` (two failure-only seam
  tests), declared at
  `src/nvrtc_compat/mod.rs:336-337`.

## Named gaps

- **builds-paused.** Heavy Rust builds are paused on this host (page-cache
  investigation). The two seam tests and every cargo row are
  `NOT_RUN(builds paused)`; they stay open and are never closed by the code
  existing.
- **device-acceptance-not-claimed.** The pinned-failure scenario's device half
  (a PTX the device rejects) is exercised in the seam test only as a closure
  result; no device ran. Device acceptance remains the companion gap recorded
  in `driver-offline-preflight`.
- **not-a-tick.** This package records the GAP-DRV-07 exit on code. The
  checkbox in `docs/review-2026/gaps.md` and every task box stay with the
  post-commit audit.
- **delta-shadows-owning-spec.** The proof gate keeps the last spec file per
  requirement id, so this delta deliberately carries the post-exit text for
  `nvrtc-sel-01`/`02` and shadows the owning package's copies in the ledger
  binding. One id still has one home directory; if either file is reordered or
  removed the ledger repoints, which is why the delta and the owning package
  must move together.

## Paths that stayed the same

- **Offline path:** `compile_ada_ptx` (`src/cuda.rs:31-70`) already compiled a
  pin alone (`:42-44`); it keeps that shape.
- **Unpinned runtime path:** `select` with no pin still iterates the
  discovered candidates newest-first, lazily, exactly as before; the list is
  now built as `order_candidates(None, discover())` so one `RUSTILIO_NVRTC`
  read decides the policy for the whole selection.

## Archive-refused delta (validator-conformance-corrections D4)

The pinned openspec 1.14.3 validator reports `[INFO] nvrtc-generation-selection/spec.md:
Archive would refuse this delta: nvrtc-generation-selection: target spec does
not exist; only ADDED requirements are allowed for new specs` because no
archived main spec exists at HEAD. Disposition: **recorded pairing, not a
conversion**. `nvrtc-sel-01` and `nvrtc-sel-02` are defined by the
`nvrtc-generation-selection` package
(`openspec/changes/nvrtc-generation-selection/specs/nvrtc-generation-selection/spec.md`,
ADDED); this delta deliberately carries their post-exit text and is a genuine
MODIFIED rendition (the first-only policy). The `## MODIFIED Requirements`
header and every requirement word stay unchanged. The delta becomes archivable
after the owning `nvrtc-generation-selection` package is archived first.
