# Design

This package closes the recorded `GAP-DRV-07` split on code: the offline
`compile_ada_ptx` path and the runtime `select()` path now share one pin
policy. It modifies `nvrtc-sel-01` (no-pin scope) and `nvrtc-sel-02`; it adds
no requirement and ticks no box.

## One policy

When `RUSTILIO_NVRTC` is set (`ENV_NVRTC`,
`src/nvrtc_compat/discovery.rs:14`), the pinned library is the whole candidate
set:

- it is attempted alone -- no discovered candidate is compiled before it,
  beside it or after it;
- it is never re-sorted relative to discovered generations;
- discovery is not consulted at all: neither `candidates()`
  (`src/nvrtc_compat/discovery.rs:68`), nor `discover()`, nor the loader probe
  runs;
- a pin that fails to load, fails to compile, or whose PTX the device rejects
  is a refusal naming the pin and its blocker, and it never advances to a
  discovered candidate.

With no pin, ordered newest-first discovery is unchanged: candidates are
compiled lazily in selection order, the next only after the previous PTX is
rejected, and the first PTX the device accepts is kept (nvrtc-sel-01).

## Where it is enforced

`select` (`src/nvrtc_compat/mod.rs:241`) branches on `override_path()`
(`:246`) before touching discovery. When pinned it delegates with the attempt
list `std::slice::from_ref(&pin)`; when unpinned it builds the ordered list
from `discover()` alone (`order_candidates(None, discover())`, one env read) and
delegates with that list. The loop lives in the private seam

```
select_from(candidates: &[PathBuf], source: &str, architecture: &str,
            compile: &mut dyn FnMut(&Path, &str, &str) -> Result<Compiled>,
            try_ptx: &mut dyn FnMut(&Compiled) -> Result<T, String>,
            pinned: Option<&Path>) -> Result<(Compiled, T)>
```

(`src/nvrtc_compat/mod.rs:276`). The first-only invariant is enforced there,
not only at the caller: when `pinned` is `Some`, the attempt list is the pinned
path itself, taken from the policy argument and never from the candidate slice.
No caller ordering of the slice can attempt a discovered candidate instead of
the pin or advance past a rejected pin.

## Refusal

A pinned failure returns `Error::Backend` from `pinned_refusal`
(`src/nvrtc_compat/mod.rs:319-324`):

```
CUDA NVRTC: pinned RUSTILIO_NVRTC library {pin} produced no usable PTX
{blocker}
discovered candidates were not tried (first-only pin policy, GAP-DRV-07)
```

The blocker is the retained compile error (which keeps the nvrtc-sel-04
wording) or the device rejection reason. When `pinned` is `Some`, `select_from`
derives the attempt list from the pin itself, so an empty pinned list is
structurally impossible; the empty-attempt refusal (`:291-295`) applies only to
the unpinned path and keeps the existing no-candidate wording.

Unpinned refusals are unchanged: `no_usable_ptx`
(`src/nvrtc_compat/mod.rs:329`) keeps its byte-identical wording, and the empty
candidate set keeps the existing "no libnvrtc candidate found; set
RUSTILIO_NVRTC" refusal.

## The seam test

`pin_policy_tests` (`src/nvrtc_compat/mod.rs:336-337`, declared `#[cfg(test)]`)
carries two always-run unit tests in `src/nvrtc_compat/pin_policy_tests.rs`, no
`#[ignore]`, no real library and no device:

- `pinned_select_attempts_only_the_pin` -- passes the pin and a discovered
  candidate to the seam with a compile closure that records every attempted
  path and fails, and a `try_ptx` that panics if reached. Asserts the attempt
  list is exactly `[pin]` and the refusal names the pin, "discovered candidates
  were not tried" and "first-only pin policy".
- `unpinned_select_tries_the_next_candidate_after_a_failure` -- with
  `pinned: None`, injects a compile failure for each candidate and asserts the
  compile order is newest first, then the next, with both blockers retained.

The fake closures inject failures only (td-01, D-REV-2): no always-run test
asserts a compiled PTX or an accepted candidate. The driver-rejection-then-
acceptance half needs a real compiler and a real device and is `NOT_RUN`; the
success-yielding companion test this section previously named was removed under
td-01.

## Documentation alignment

The module doc (`src/nvrtc_compat/mod.rs:11-14`) states the first-only pin
policy; `select`'s doc comment (`:228-240`) states it and cites GAP-DRV-07 and
nvrtc-sel-02; and the runtime call-site comment in `Cuda::new`
(`src/cuda.rs:106-112`) was corrected to say one pin policy holds in both
paths. The offline `compile_ada_ptx` comment and code already compiled the pin
alone (`src/cuda.rs:42-44`).

## Evidence

Static review only. Heavy Rust builds are paused on this host (page-cache
investigation), so no `cargo test` or build ran and every validation row is
`NOT_RUN(builds paused)`. The exit is implemented on code at this commit; the
proof rows stay open until builds resume, and the post-commit audit owns every
tick.
