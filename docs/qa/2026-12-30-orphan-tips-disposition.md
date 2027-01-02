# Orphan pre-rewrite tips: disposition (2026-12-30)

Owner ruling: "you need to merge them in or discard." This record is the
disposition and its evidence. The two full manifests are session-local
analysis artifacts (untracked, outside the repository; their findings are
summarized here so the decision stands on repository evidence).

## What the five tips are

The five local-only tips in the shared clone are orphaned pre-rewrite
history: root `f1955b4fc0f87922320f0160ae39af01faf6623d` versus the current
lineage root `088ca0bd7761975652230a68a0b8c7e121414fe5` (same first subject,
different SHA — the history was rewritten once). `work/first-repeat-gate`
equals the orphan `main` tip and has zero unique commits; the others nest or
fork from it (the real decision surface is 29 unique commits plus the
`queue-wave2` log line).

## Evidence for discard (measured)

- Patch equivalence: 120/228 `queue-wave2` commits and 98/117
  `openspec-automated-run` commits are patch-equivalent to commits already in
  the current lineage (`git cherry`, patch-id).
- Content equivalence: every substantive path is byte-identical at HEAD
  (`src/bank_ceiling.rs`, `src/driver/probe.rs`, `openspec/gate-config.json`)
  or present as an evolved successor (`src/driver.rs` 8048 → 8247 B adding the
  feature-gated `preflight` module, `src/quant_codecs/`
  split with the same symbols, `src/nvrtc_compat/` split, the driver OpenSpec
  package evolved +684/−274). Research notes and benchmark records exist in
  the current tree sanitized and relocated (`docs/history/`), and
  `docs/review-2026/pr-recovery.md` is the surviving value map for the
  recovery lines.
- Cherry-pick simulation in throwaway clones: 0 of 8 sampled commits applied
  cleanly; the clean-looking ones re-added files whose evolved twins already
  live on main (the trap the manifests document).
- Privacy: the tips carry host names and PCI IDs dozens of times — the exact
  categories `CLAUDE.md` forbids in repository content (the three host names
  are deliberately not listed here: this record is tracked content too). The
  current tree enforces this with the topology-hygiene gate. Re-publishing
  the tips would re-introduce exactly the removed content
  `openspec/COLLABORATION.md` warns about (`:175`; "The history was rewritten
  once; a stale clone that pushes can bring removed content back").
- The remaining content is automation logs (`queue: NOT_RUN …`,
  `digest-followups: NEXT-…`) that the rewrite deliberately dropped; the
  current tree's own stub records that the backlog "lives in the local
  infra-info drop (gitignored); nothing program-foreign is tracked here".

## Disposition

Merge: nothing. Discard: the five tips, as superseded content whose value is
already carried by the current lineage. Magnitudes [measured]: the queue line
carries 228 unpushed commits — two overlapping views of that same set: 120
are patch-equivalent to current commits, and 151 are unique when counted
against its sibling tip (do not add the two numbers) — and the remainder are
automation logs the rewrite dropped. The research lines carry 29 unique
commits beyond their shared prefix, all superseded; the prefix tip has zero
unique commits. The value landed where the current tree keeps it:
`docs/review-2026/pr-recovery.md` as the surviving value map, and the
`recover-cpu-verification` and `recover-packed-dense` packages as the
governing contracts the queue-line work feeds. The local branches are removed
after this record lands; branches checked out in other worktrees are reported
and left in place until their checkout moves. No protected ref is touched, no
force push occurs, and the claim ledger is not edited.

The alternate-driver track is untouched by this bookkeeping: the driver-track
research is discarded as superseded, which executes nothing — the
alternate-driver contract, the device track and every NOT_RUN row stand
unchanged, and this retirement authorizes nothing. Do not recreate
`openspec/AUTOMATED-RUN-QUEUE.md` or a tracked digest-backlog file; the
backlog lives in the local, gitignored infra-info drop, and
`docs/RELEASING.md:11` independently bars automation logs outside
`docs/qa/automated-runs/` from counting as changes.

Remote-side note: three GitHub pull-request head refs still hold orphan-lineage
commits server-side — `refs/pull/1/head` (the native-gates tip),
`refs/pull/2/head` (the queue tip) and `refs/pull/4/head` (a further orphan
line, 133 commits past the shared root, not an ancestor of the five tips).
They are the surviving resurrection paths and are the owner's console to
close; until then this record is the standing instruction not to branch from
them. The enumeration is measured against the live ref list at record time
and should be re-checked before anyone relies on it being complete.

One infrastructure finding was checked and repaired in the same window. The
server default branch resolves to the `main` line, not to an orphan tip
[measured twice: `git ls-remote origin HEAD` first matched
`26160708f2ce1e0a58905dd17a5cf1ac50ca6085` and later
`ad09a5d77f4e3e604d199b4e2f8d18a43c4bca35` as `origin/main` advanced — the
direction holds, the SHA moves with main]. The shared clone's local `main`,
however, was parked on the orphan `first-repeat-gate` tip
(`1ec0f3f8c02504204d0e85317b129d72454011d9`), which is the one ref a casual
`git checkout main` there would have landed on; it has been repaired to
`ad09a5d77f4e3e604d199b4e2f8d18a43c4bca35` (`origin/main`) after verifying
no worktree checked it out [measured, `git worktree list`]. The orphan tip
itself remains reachable from the surviving `work/native-gates-and-bench`
branch and the pull head refs above until those are closed.
