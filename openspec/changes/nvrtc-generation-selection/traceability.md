# Traceability

Requirement IDs (`nvrtc-sel-01`..`04`) live in
[`specs/nvrtc-generation-selection/spec.md`](specs/nvrtc-generation-selection/spec.md)
and are marked in source comments. The offline suite is discoverable through
`cargo test --locked`, which needs no device; test names are cited below and no
aggregate count is claimed. Line references are at the committed HEAD.

| Requirement | Source markers | Offline evidence | Disposition |
| --- | --- | --- | --- |
| nvrtc-sel-01 multi-generation compilation | `src/cuda.rs:106`; `src/nvrtc_compat/mod.rs:17`; the `select` loop at `src/nvrtc_compat/mod.rs:241-270` | code path only; the compile-then-load loop needs a device (`try_ptx` loads a module) | implemented; device exercise NOT_RUN (out-of-envelope history) |
| nvrtc-sel-02 explicit override | `src/cuda.rs:23`, `src/cuda.rs:106`; `src/nvrtc_compat/discovery.rs:5-6,64`; `src/nvrtc_compat/mod.rs:17` | `parses_versioned_library_names`, `override_stays_first_while_discovered_sort_newest`, `override_named_like_a_version_still_sorts_first`, `dedup_collapses_aliased_paths_to_first_spelling` (`src/nvrtc_compat/mod.rs`) | implemented and unit-tested offline |
| nvrtc-sel-03 observed toolkit | `src/cuda.rs:106`, `src/cuda.rs:117,132-134` (`nvrtc=<major>.<minor>`) | code path; the description is rendered only on a device | implemented; rendering exercised only by a device run, NOT_RUN in-envelope |
| nvrtc-sel-04 fail closed | `src/cuda.rs:106`; `src/nvrtc_compat/mod.rs:17,325-330`; `src/nvrtc_compat/discovery.rs:6` | `failure_report_names_every_candidate_blocker`, `open_failure_names_the_path_and_stage` (`src/nvrtc_compat/mod.rs`) | implemented and unit-tested offline |

The forced-driver negative is related but out of this package's evidence scope:
`nvrtc-sel` does not depend on nvdriver, and the forced-assertion host run is
out-of-envelope history (SPRINTS rule 2 is VFIO-only; no waiver exists).
`nvrtc-sel-01` (no-pin scope) and `nvrtc-sel-02` (first-only when pinned) are
modified by the companion package
[`nvrtc-pin-first-only`](../nvrtc-pin-first-only/proposal.md), whose delta sits
under this owning capability directory; the rows above describe the committed
pre-exit tree and their dispositions do not change there.

No success, parity, throughput or device-acceptance claim rests on a test
double. The cited tests exercise real name parsing, ordering, dedup and
error-report code; the only in-code doubles-free surface is the FFI boundary,
which is reachable only with an actual toolkit library.
