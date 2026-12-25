# Recover packed dense slice replay (proposed)

Status: proposed companion to the seven `product-*` tracks of `local-inference-2026`, not a formal child of that plan and not registered in its sprint plan. Nothing here is implemented, measured, accepted or enabled; no model run, pack download, device, driver or weight work is authorized. Kept disabled by default and requires no new weights.

## Why

The alternate-driver research branch is merged: `research/alternate-driver-support` is part of the reviewed main at `461c9ca`. The packed dense replay assets are not from that branch. They come from PR #2's `work/queue-wave2` line, which targets the driver branch and is separate and unmerged, so the assets and their measured caveats exist only in review history. The existing P4.1/P4.2 product contracts are design-only and do not describe these concrete replay surfaces.

## What Changes

- Add the proposed capability `dense-slice-replay` as a future OpenSpec package, not a runtime feature.
- Record the reuse order and the replay boundaries: codec row decode from checked block geometry, closed shard binding, exact `gate`/`up` plus bounded `down` reduction, text/token/head assertions, and in-order ring emission.
- Preserve the synthetic test vectors and the artifact-specific gate design without copying them into default execution paths.

## Impact

Documentation and future-spec only. No serving path, model loader, device operator, performance claim or support claim changes. This package is a proposal complementary to the `product-efficiency`, `product-core`, `product-loopback` and `product-evidence` contracts of the seven-track plan; it supplies reusable dense-slice replay detail those tracks leave open, and it neither duplicates nor supersedes any of them or their exit gates.
