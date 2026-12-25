# Capability plan — alternate driver support

**State:** active, not published. This plan mirrors the active change at
`openspec/changes/alternate-driver-support/`; publication into `openspec/specs/`
happens at archive time, if the change is archived.

## Capabilities

| Capability | Requirements | Current evidence |
| --- | --- | --- |
| `cuda-driver-selection` | `drv-sel-01..06` | 6/6 marker-covered; unit and CLI tests; no hardware run |
| `nvdriver-ci-lane` | `drv-lane-01..06` | 3/6 marker-covered; `-01`, `-03`, `-05` dispositioned `NOT_RUN` |

## Route

| Sprint | Goal | Gate |
| --- | --- | --- |
| 01 | Research and fail-closed probe | local gates green |
| 02 | Proprietary Pascal baseline | `CUDA parity PASS` on sm_61 |
| 03 | VFIO nvdriver experiment | H1 pass or documented boundary |
| 04 | Lane provisioning | runner online, preflight passes |
| 05 | First green run and evidence | 3/3 green |
| 06 | Promotion and archive | recorded decision |

Full briefs: [`../../changes/alternate-driver-support/sprints/`](../../changes/alternate-driver-support/sprints/).

## Promotion criteria

- Three consecutive green runs on the pinned driver, device and image.
- A complete evidence bundle naming the tested cell.
- No requirement left `NOT_RUN` without an owner and reason.
- A recorded D-5 decision before the lane becomes blocking.

## Non-claims

No nvdriver hardware run exists. The capability plan is a route, not evidence.
