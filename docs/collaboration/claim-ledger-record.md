# Claim-ledger record: the retired slice-ledger branch

Read-only archive. Claim state moved from the `slice-ledger` branch to the git
ref `refs/claims/ledger`. This page records the retired branch so its history
stays citable after the branch is deleted. Nothing here is a live claim; the
live state is the claim ref.

- Retired branch: `slice-ledger`
- Root commit: `b48514b`
- Tip commit: `c51a33e78162ff2e9e9375da4a2686b92c37d686`
- Tree at the tip: `BOARD.md`, `PARTITIONS.md`, `events/<SL>.jsonl`,
  `partitions/<PT>.jsonl`

The table lists every event in `events/*.jsonl` and `partitions/*.jsonl`, in
tree order. `commit` is the short submitted or accepted revision the event
names; `note` is the reviewer-note path recorded on an acceptance (blank where
the event type carries none). Times are UTC.

## Event index

| Unit | Type | Time (UTC) | Agent label | Commit | Note path |
| --- | --- | --- | --- | --- | --- |
| SL-0002 | claim | 2026-12-27T05:08:40Z | scratch-a | | |
| SL-0002 | release | 2026-12-27T05:09:01Z | scratch-a | | |
| SL-0002 | claim | 2026-12-27T18:01:56Z | claude-day-2026-12-27 | | |
| SL-0002 | submit | 2026-12-27T21:57:58Z | claude-day-2026-12-27 | 559c5c0077b4 | |
| SL-0002 | reject | 2026-12-27T22:00:55Z | auditor-p01b-2026-12-27 | | |
| SL-0002 | submit | 2026-12-27T22:01:22Z | claude-day-2026-12-27 | 87b52e487391 | |
| SL-0002 | accept | 2026-12-27T22:01:39Z | auditor-p01b-2026-12-27 | 87b52e487391 | docs/review-2026/audit/p01b-2026-12-27.md |
| SL-0004 | claim | 2026-12-27T22:02:49Z | writer-p02b-2026-12-27 | | |
| SL-0004 | block | 2026-12-27T23:01:08Z | writer-p02b-2026-12-27 | | |
| SL-0004 | unblock | 2026-12-27T23:47:32Z | writer-p02b-2026-12-27 | | |
| SL-0004 | submit | 2026-12-27T23:47:39Z | writer-p02b-2026-12-27 | 5c7396926a77 | |
| SL-0004 | reject | 2026-12-27T23:56:35Z | auditor-p02b-2026-12-27 | | |
| SL-0004 | submit | 2026-12-27T23:57:18Z | writer-p02b-2026-12-27 | 99ebb85b46f6 | |
| SL-0004 | accept | 2026-12-28T00:07:55Z | auditor-p02b-2026-12-27 | 99ebb85b46f6 | docs/review-2026/audit/p02b-2026-12-27.md |
| SL-0005 | claim | 2026-12-28T00:09:10Z | writer-p11-2026-12-28 | | |
| SL-0005 | submit | 2026-12-28T00:29:52Z | writer-p11-2026-12-28 | 3cf8a09eebb8 | |
| SL-0005 | reject | 2026-12-28T00:39:58Z | auditor-p11-2026-12-28 | | |
| SL-0005 | submit | 2026-12-28T00:56:36Z | writer-p11-2026-12-28 | 58036c2ac4d3 | |
| SL-0005 | accept | 2026-12-28T01:01:41Z | auditor-p11-2026-12-28 | 58036c2ac4d3 | docs/review-2026/audit/p11-2026-12-28.md |
| SL-0009 | claim | 2026-12-27T22:02:51Z | writer-p31a-2026-12-27 | | |
| SL-0009 | submit | 2026-12-27T22:32:33Z | writer-p31a-2026-12-27 | 62f8728ce39b | |
| SL-0009 | reject | 2026-12-27T22:52:05Z | auditor-p31a-2026-12-27 | | |
| SL-0009 | submit | 2026-12-27T22:52:14Z | writer-p31a-2026-12-27 | 74d810854e09 | |
| SL-0009 | accept | 2026-12-27T22:52:54Z | auditor-p31a-2026-12-27 | 74d810854e09 | docs/review-2026/audit/p31a-2026-12-27.md |
| SL-0011 | claim | 2026-12-27T22:02:57Z | writer-p32a-2026-12-27 | | |
| SL-0011 | submit | 2026-12-27T22:21:26Z | writer-p32a-2026-12-27 | 6bfde0308887 | |
| SL-0011 | reject | 2026-12-27T22:38:50Z | auditor-p32a-2026-12-27 | | |
| SL-0011 | submit | 2026-12-27T22:39:15Z | writer-p32a-2026-12-27 | a7b20e9d99d0 | |
| SL-0011 | accept | 2026-12-27T22:39:54Z | auditor-p32a-2026-12-27 | a7b20e9d99d0 | docs/review-2026/audit/p32a-2026-12-27.md |
| PT-0001 | claim | 2026-12-28T16:53:56Z | claude-lead | | |
| PT-0009 | claim | 2026-12-28T02:09:24Z | writer-p41a-2026-12-28 | | |
| PT-0009 | heartbeat | 2026-12-28T02:12:17Z | writer-p41a-2026-12-28 | | |
| PT-0009 | submit | 2026-12-28T03:05:49Z | writer-p41a-2026-12-28 | 33dd529df1c4 | |
| PT-0009 | reject | 2026-12-28T03:10:05Z | independent-p41a-reviewer | | |
| PT-0009 | submit | 2026-12-28T03:10:10Z | writer-p41a-2026-12-28 | 4319e771ca88 | |
| PT-0009 | reject | 2026-12-28T03:17:19Z | independent-p41a-reviewer | | |
| PT-0009 | release | 2026-12-28T03:17:23Z | writer-p41a-2026-12-28 | | |
| PT-0009 | claim | 2026-12-28T03:17:27Z | writer-p41a-acceptance-2026-12-28 | | |
| PT-0009 | submit | 2026-12-28T03:17:41Z | writer-p41a-acceptance-2026-12-28 | 4319e771ca88 | |
| PT-0009 | accept | 2026-12-28T03:17:54Z | independent-p41a-reviewer | 4319e771ca88 | openspec/changes/product-efficiency/reviews/p41a-packed-descriptors.md |
| PT-0010 | claim | 2026-12-28T04:15:16Z | pt0010-writer | | |
| PT-0010 | release | 2026-12-28T14:40:16Z | pt0010-writer | | |
| PT-0010 | claim | 2026-12-28T14:40:22Z | pt0010-writer | | |
| PT-0010 | submit | 2026-12-28T14:40:28Z | pt0010-writer | d20a9a99d639 | |
| PT-0010 | accept | 2026-12-28T14:40:34Z | pt0010-sonnet-review | d20a9a99d639 | openspec/changes/product-efficiency/reviews/p41b-packed-operators.md |

## Reading the branch source

The archive was read from the local remote-tracking ref without mutation:

```sh
git log -1 --format=%H origin/slice-ledger            # c51a33e78162ff2e9e9375da4a2686b92c37d686
git rev-list --max-parents=0 origin/slice-ledger      # b48514b
git ls-tree -r --name-only origin/slice-ledger
git show origin/slice-ledger:events/<SL>.jsonl
git show origin/slice-ledger:partitions/<PT>.jsonl
```

This is history, not a queue. Legacy SL events stay readable for the replay gate
and are never extended.
