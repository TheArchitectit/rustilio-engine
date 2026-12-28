# Sprint plan — product-loopback (P2)

Parent: `local-inference-2026`. Work queue: [tasks.md](tasks.md). Briefs: [01-text-contract.md](sprints/01-text-contract.md) and [02-request-lifecycle.md](sprints/02-request-lifecycle.md). This plan is a route and handoff map, not a completion claim.

Entry to P2: P0 baseline, P1.1 artifact identity, P1.2 immutable model versus request state with two owned graphs, and the P3.2a admission/resource contract. No P2 sub-sprint is accepted before both P1.2 and that contract are recorded.

## Route
| Sub-sprint | Goal | Depends on | Owner role | Reviewer role | Effort | Exit gate |
| --- | --- | --- | --- | --- | --- | --- |
| P2.1a | Pack-scoped text, stop, reasoning and tool contracts | P0, P1.1, P1.2, admission contract | contract writer | protocol auditor | 2.5 days | Corpus and independent oracle pass on primary, second graph and calibration; malformed inputs reject |
| P2.1b | JSON/SSE differential matrix, API and SDK limits | P2.1a | protocol writer | client auditor | 1.5 days | One corpus normalizes equal across transports; pinned SDK matrix reads both modes |
| P2.2a | Session isolation and observed cancellation | P1.2, P2.1b | runtime writer | concurrency auditor | 2 days | Two sessions, two graphs, exact independent outputs; cancel yields no success and no next decode |
| P2.2b | Bounded admission, backpressure and scheduler | P2.2a, admission contract | scheduler writer | resource auditor | 2 days | Queue and budget bounds reject before allocation; next request succeeds after overload |
| P2.2c | Explicit host exposure: scope, credential and allowlist (near-term) | P2.2a | runtime writer | network exposure auditor | 1.5 days | Loopback stays the default; one declared scope admits only its clients behind the credential and `Host` allowlist; an unresolvable scope refuses to start |

The owner executes and records; the named reviewer is a separate session that re-runs the gate and reads artifacts. Roles are not assignments.

## Why this order
- P2.1a first: a transport matrix over an undeclared template, stop set or tool mode would encode guesses.
- P2.1b next: JSON and SSE must share one tested event sequence before lifecycle failures are classified.
- P2.2a next: cancellation and isolation are per-session facts, independent of queue policy.
- P2.2b last: admission needs the resource contract and a trustworthy cancel/release path.
- P2.2c after P2.2a: exposure reuses the session and terminal-outcome contract, and an exposed listener must not precede a trustworthy cancel/release path. It is owner-prioritized near-term (2026-12-28) so an external client can be tested against the server.

## Rollback and evidence
Each sub-sprint is reversible on its own. P2.2b ships behind a default-off scheduler switch with the verified serial handler retained. A red gate reverts that sub-sprint only, records `NOT_RUN` with the blocker, and never weakens a gate to green. Evidence is a QA note naming the pinned pack identity, template/tokenizer revisions, commands, raw outputs, oracle hashes and reviewed head; no model, SDK or credential bytes enter the repository.

## Stop conditions
Stop and record if answer text contains a control marker, an undeclared pack is inferred from a header, JSON and SSE disagree on content/usage/finish, a cancel or disconnect yields success, sessions share state, a queue or buffer grows unbounded, allocation precedes rejection, or a throughput claim is made.
