# Traceability

The requirements of this delta are three **modified** ids, each restating an
existing requirement of another package with its id added and its substance
unchanged:

- `gate-int-05` — "The definition of done counts tracked gate inputs only"
  ([`specs/gate-integrity/spec.md`](specs/gate-integrity/spec.md)), found in
  `product-evidence`.
- `alpha-rel-03` — "The cadence limit fails closed at the threshold"
  ([`specs/alpha-releases/spec.md`](specs/alpha-releases/spec.md)), found in
  `alpha-release-discipline`.
- `chat-api-02` — "Token budget precedence is rejection, not override"
  ([`specs/local-chat-api/spec.md`](specs/local-chat-api/spec.md)), found in
  `qwen36-local-chat-api`.

Every row in [`tasks.md`](tasks.md) is unchecked and no requirement is verified.
The disposition column is the current state; the evidence class is the class the
row would need to close, and no row is closed by plan text.

| Requirement | Task rows | Evidence class needed | Disposition |
| --- | --- | --- | --- |
| gate-int-05 the definition of done counts tracked inputs only | restate verbatim with id; named gap "no executable surface" | inspected (documentation review) | unproven — no executable surface |
| alpha-rel-03 the cadence limit fails closed at the threshold | restate verbatim with id; `# spec: alpha-rel-03`; default-and-candidate refusal test | measured (`python3 -B tests/test_release.py`) | open |
| chat-api-02 token budget precedence is rejection, not override | restate verbatim with id; `// spec: chat-api-02`; conflicting-pair test | measured (`cargo test --locked --features cuda`) | open |

The ids are assigned and the two source bindings exist at this commit, but no
disposition changes: a row closes only on its measured evidence, and
`chat-api-02`'s cargo proof is `NOT_RUN(builds paused)`.

## Source map

- **`gate-int-05` marker:** none. The requirement is procedural — it composes
  the definition of done from tracked gate inputs and makes the untracked
  `.devgate/` overlay optional. There is no executable surface to mark.
- **`alpha-rel-03` marker:** `# spec: alpha-rel-03` (`tests/test_release.py:273`),
  the first line of `TestCountingAndLimits.test_threshold_refused_in_default_and_candidate_modes`
  (def at `:272`), which asserts the threshold refusal in both default and
  candidate mode.
- **`chat-api-02` marker:** `// spec: chat-api-02` (`tests/local_chat_api.rs:51`),
  directly above the `#[test]` of `loopback_chat_has_structured_stops_usage_and_errors`
  (fn at `:74`), which sets `both["max_tokens"] = json!(99)` (`:124`) against the
  body's `max_completion_tokens` — the conflicting pair the requirement rejects
  with a client error and no model work.

## The three requirements already existed

`openspec/changes/evidence-governance-addenda/design.md` previously recorded
O-REV-2, O-REV-5 and O-REV-6 as **none — named gap**, owed a delta. The enforcing
requirement already existed; it carried no id, so no marker could bind it and
the ledger could not count it. This package assigns the ids, restates each
requirement verbatim, and binds the two that have a test. The addenda design
table, its traceability rows, its closing paragraph and the `openspec/SPRINTS.md`
line that called the three a named gap are corrected to point here.

## Named gaps

- **gate-int-05-no-executable-surface.** `gate-int-05` has no source binding by
  design: no executable surface; enforced by the tracked-input rule and the
  SPRINTS definition of done. It stays unproven, and the absence is the named
  reason, not a missing proof hidden by a marker.
- **builds-paused.** Heavy Rust builds are paused on this host (page-cache
  investigation). The `chat-api-02` row and both cargo validation rows are
  `NOT_RUN(builds paused)`; they stay open and are never closed by the binding
  existing.
- **id-assignment-only.** This package changes no requirement or scenario word.
  It is an id-and-binding change: the requirement-block of each of the three
  matches the source package requirement-block exactly, except for the added id
  line.
- **not-a-tick.** The three task groups record the id assignments and bindings
  at this commit. Every checkbox stays with the post-commit audit.

## Archive-refused deltas (validator-conformance-corrections D4)

The pinned openspec 1.14.3 validator reports `[INFO] ... Archive would refuse
this delta: <capability>: target spec does not exist; only ADDED requirements
are allowed for new specs` for `alpha-releases`, `gate-integrity` and
`local-chat-api`. Each is dispositioned as a **recorded pairing**, not a
conversion: the requirement already exists in another package, so the delta is
a genuine MODIFIED rendition and its operation header stays `## MODIFIED
Requirements`.

| This delta | Restated from | Disposition |
| --- | --- | --- |
| `gate-int-05` | `product-evidence` (`gate-integrity`) | pairing recorded above; archive INFO recorded, header unchanged |
| `alpha-rel-03` | `alpha-release-discipline` (`alpha-releases`) | pairing recorded above; archive INFO recorded, header unchanged |
| `chat-api-02` | `qwen36-local-chat-api` (`local-chat-api`) | pairing recorded above; archive INFO recorded, header unchanged |

No requirement text or id is altered by this disposition. The package becomes
archivable when the paired source package is archived first.
