# Sprint 01 — baseline ledger (P0.1a and P0.1b)
**Entry / dependencies:** the P0 package is proposed and read-only; `188dfde` is readable; no model, hardware or live service is needed.
**Owner role:** evidence writer. **Reviewer role:** independent auditor in a different session. No named assignee.
**Effort:** 1.5 days total (P0.1a 0.5, P0.1b 1.0).
**Rollback:** documentation only. Supersede a ledger entry with a new dated entry or revert the package files; never rewrite history, delete snapshot evidence or move the pin.

## P0.1a — pin, provenance and snapshots

**Entry / dependencies:** none beyond the package entry.
**Deliverables:** (1) ledger pin with the full `188dfde` identity, the `582794f` docs-only distinction and the controlled evidence-class vocabulary (measured, inspected, inferred, unverified; `NOT_RUN` excluded), with operational detail held in infra-info and repo-relative paths only; (2) reference provenance table with source, revision, retrieval method and one evidence class per row; (3) snapshot index; (4) drift record for the working tree and branch tips.
**Checks / tests:** every fact names a path and revision; every row carries exactly one evidence class and no `NOT_RUN` class; every snapshot is marked non-baseline; no row or filename carries a host name, account name, absolute private path, serial or topology detail; a reader can distinguish baseline, reference, snapshot and working-tree evidence without asking the writer.
**Pass:** all four deliverables are complete and the reviewer reproduces the pin and labels. Only the independent reviewer then writes `**Audited sub-sprint acceptance:** P0.1a at \`<full-reviewed-head>\`.` in this child's `tasks.md` section, with its report citation, before ticking 1.1–1.2. That proposed-package exception is specified in the 2026-12-26 design addendum; an unmarked checked task still fails the structural gate.
**Stop:** any fact lacks a revision or label, or a snapshot, docs-only successor or working tree is used as baseline; record `NOT_RUN` with the blocker.
**Evidence:** the ledger record and the reviewer note, kept with the artifact.

## P0.1b — portfolio manifest and workload contracts

**Entry / dependencies:** P0.1a pin and provenance accepted.
**Deliverables:** (1) manifest rows for Qwen4 35B-A3B, Muse Glimmer 30B, Inkling-2-Mini, Ling 3.0, compact Qwen3 and Qwen3.8 2B Q6_K, Flash-Next and DeepSeek V4.1 with the identity tuple and coverage state; (2) alias, duplicate and unknown-field record; (3) rejection list including the DeepSeek 2/5 partial set and the absent historical 35B; (4) workload contracts for primary daily, second graph, calibration and beyond-memory with quality, performance and minimum sample count declared before results, a single sample labelled smoke, and the numeric sample floor recorded as an open `NOT_RUN` with owner `rustilio maintainers`, expiry `2027-01-25` (D-8 settlement).
**Checks / tests:** identity is by `(dev, ino, len, mtime/ctime, whole-file SHA-256 where available)`; hardlink aliases share one budget; a same-size different-inode asset is not a match; header presence, filename or quant label is not completeness, fit, pairing or usable context; an empty target is `NOT_RUN`.
**Pass:** every admitted row has identity and declared targets, and the reviewer finds no header-only or partial asset described as complete, fit, paired or usable. The independent reviewer applies the same named full-head acceptance-marker rule as P0.1a before ticking 1.3–1.4; a content review without that marker does not satisfy this acceptance condition.
**Stop:** a candidate cannot be identified, or a target would be written after a result; leave the row rejected or open and record `NOT_RUN`.
**Evidence:** manifest, contract rows and reviewer note; header verification remains a future owner-authorized check.
