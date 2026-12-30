# Independent review — PT-0015 calibration parity and fit

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `587fd38e37670ed3078c2992dde865c6d3818321` (round 1),
  `86af5c6234d0f434c06105f54f1328cc19bcc726` (repairs), and the main-first
  merged head `6ad26896bc0a2f897df2aa7bf62ee33d191e6ad1` (alpha.54 merge;
  code identical to the repaired head).
- **Verdict:** ACCEPT at `86af5c6234d0f434c06105f54f1328cc19bcc726`; the
  merged head carries the same code.
- **Scope:** `tests/calibration_parity.rs`, the calibration evidence note, the
  product-accelerator-10/-13 closure rows, and the four owner notes riding
  this branch (calibration-backend ruling, model ordering, PT-0023 holder
  follow-up, AIGGP integration).
- **Rounds:** round 1 CHANGES REQUESTED with three findings (below) plus a
  precedent-citation question; repairs at `86af5c6234d0f434c06105f54f1328cc19bcc726`; round 2 ACCEPT.

## Findings and dispositions

1. **HIGH — context-guard off-by-one (fixed).** The device test prepared
   `max_context = prompt + expected`, so the runtime's context guard fired one
   token before the decoder could observe EOS and a correct device would have
   reported `ContextLimit` instead of `Eos`. Fixed with one position of
   headroom (`prompt + expected + 1`) and a comment naming the guard.
2. **MEDIUM — evidence overclaim (fixed).** The note said the harness
   "proves" the packed path on the CPU half; only the CPU reference test
   executes. Reworded: the harness contains the packed-path wiring and the
   tolerance contract; the packed path and the CPU-versus-device comparison
   are `NOT_RUN` here.
3. **LOW — closure wording (fixed).** The product-accelerator-10 row said the
   harness "drives" the packed path; now "contains the device half that, when
   run, drives" it. The -13 row was already correct.
4. **Precedent citation (answered).** The ruling note's D-LI-05 precedent is
   commit `c6d7457b5f8059b792aa78ddbbb9ee245226e087`, which cleared the
   ratified D-LI-05 blocker from SL-0015's registry row — the same operation
   the calibration-backend ruling performs. Citation added to the note.

## What the reviewer verified

- The repaired context headroom lets generation reach EOS under the
  predeclared tolerance; the teacher-forced half still fits.
- The evidence and closure rows now state exactly what is wired versus what
  has run; no `PASS` is claimed for the device half.
- Owner notes are factual: the MiniCPM5 ordering figures match the register,
  the AIGGP note carries no private paths, and the PT-0023 follow-up's
  `Terminal::from_outcome`/`from_status` references exist.
- Conventions: no task boxes ticked, status columns untouched, ids
  single-home, no secrets or private paths, no abbreviated SHA offered as a
  pin.

## Read-only gates run by the reviewer

- `scripts/check-openspec-sync.py` — PASS (22 checked).
- `scripts/check-work-branches.py` — PASS.
- `scripts/check-gate-lines.py` — PASS (7 matcher cases).
- `scripts/check-product-plan.py` — red with 59 pre-existing errors, none
  attributable to this change (no scenario/header text modified).

The lead's smoke compile of the calibration test target passed at the
repaired head; the full battery runs at the merged landing head.
