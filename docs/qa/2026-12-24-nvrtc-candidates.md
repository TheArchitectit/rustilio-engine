# NVRTC candidate inventory — CachyOS host, no device opened

**Date:** 2026-12-24
**Branch:** `work/queue-wave2` (queue item 15)
**Host:** build-host, CachyOS Linux, kernel 7.3.9-1-cachyos
**Host GPU state:** two Pascal cards visible (`GTX 1080 Ti`, `GTX 1080`) via
`nvidia-smi`; **no device call, no module load, no driver install, no service
restart, no device reset and no kernel execution was performed by this item.**
**Command:** `scripts/check-nvrtc-candidates.sh` (`rustilio-engine nvrtc-candidates`)

The queue row names "a host without a GPU". That premise did **not** hold: the
host has two GPUs and a CUDA 12.9 toolkit. The item's device-free half was still
executed because the inventory path only opens libraries and calls
`nvrtcVersion`; it initialises no CUDA context. The GPU presence is recorded
here as a deviation, not silently dropped.

## What was added

- `rustilio-engine nvrtc-candidates` — report-only inventory of the libraries
  the selector would try, in compile order, with the parsed generation, the
  version reported by `nvrtcVersion`, and the source (`override`/`discovery`).
- `scripts/check-nvrtc-candidates.sh` — runs that command; never compiles a
  kernel, never opens a device. Optional first argument tees the report.
- Unit tests for override precedence, dedup, pure version order and the exact
  report text (7 NVRTC tests, was 3).

## Inventory on this host

No override set:

```text
# NVRTC candidate inventory (no device, no kernel compilation)
env=RUSTILIO_NVRTC
override=unset
candidates=0
index	selected	source	generation	toolkit	path
selected=none
verdict=no-candidates; compile_all fails closed (nvrtc-sel-04)
```

With the operator override the engine's own installed toolkit is found:

```text
override=/opt/cuda/lib64/libnvrtc.so.12
candidates=1
index	selected	source	generation	toolkit	path
0	yes	override	12	12.9	/opt/cuda/lib64/libnvrtc.so.12
selected=/opt/cuda/lib64/libnvrtc.so.12
```

`compile-ptx` with that override succeeds host-side (PTX emit only):

```text
.version 8.8
.target sm_89
.address_size 64
```

`compile-ptx` without the override on the same host:

```text
error: CUDA NVRTC: no libnvrtc candidate found; set RUSTILIO_NVRTC
```

## Ordering and override, as implemented

| Rule | Behaviour | Test |
| --- | --- | --- |
| `RUSTILIO_NVRTC` (spec `nvrtc-sel-02`) | unconditional first candidate | `override_precedes_every_discovered_generation` |
| empty `RUSTILIO_NVRTC` value | treated as unset | inspection (`configured_override`) |
| discovery order | generation major descending, then path | `no_override_keeps_pure_version_order` |
| duplicate paths | override is never repeated by discovery | `override_is_not_repeated_by_discovery` |
| name parsing | only `libnvrtc.so.<N>` yields a generation | `parses_versioned_library_names` |
| dedup | identical paths collapse after the order sort | `orders_newest_generation_first_and_deduplicates` |

## Findings from the audit

**F1 — the override could be demoted (fixed).** `discover()` pushed the
`RUSTILIO_NVRTC` path and then ran the newest-first sort over the whole list, so
an explicitly chosen older generation sorted *after* a newer discovered one.
That contradicts spec `nvrtc-sel-02` ("SHALL be tried before discovery") and the
design note ("Candidates come from `RUSTILIO_NVRTC` (first)"). The override is
now prepended after ordering, so it is always index 0. The pre-change order was
read from source, not observed as a live failure; the new test pins the
invariant from here on.

**F2 — the fail-closed error did not name the blocker (fixed).** When candidate
paths existed but none was loadable, `compile_all` reported
`no toolkit produced PTX` with an empty detail list. Each unloadable candidate
is now retained as `<path>: not loadable as NVRTC (no nvrtcVersion)`, per
`nvrtc-sel-04`.

**F3 — discovery directories miss `/opt/cuda` on Arch/CachyOS (recorded, not
changed).** `ldconfig -p` resolves `libnvrtc.so.12 -> /opt/cuda/lib64/`, but the
hardcoded list only searches `/usr/local/cuda/lib64`,
`/usr/local/cuda/targets/x86_64-linux/lib`, `/usr/lib/x86_64-linux-gnu`,
`/usr/lib64` and `/usr/local/lib`. On this host that means zero candidates until
`RUSTILIO_NVRTC` is set. Widening the search list changes selection on every
host, so it is left to its own owner-reviewed item; the workaround is the
documented override, demonstrated above.

## What this proves

The compile order the selector walks is now inspectable without a device, the
explicit override is deterministically first, and the retained failure text
names the path that blocked compilation.

## What this does not prove

- No device, driver, module or PTX-acceptance result: nothing was initialised
  or executed, so the mixed-toolkit selection cell remains the build-host evidence
  in `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md`.
- No multi-candidate ordering was observed with two live toolkits on a single
  host; that ordering is covered by unit tests only.
- Nothing about PTX 8.8 being accepted by this host's Pascal driver; the
  emitted module was never loaded.
