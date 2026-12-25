# Traceability — product-core (P1)

**State:** proposed. Every row is a planned gate; no requirement is implemented, exercised or signed off. Evidence names are future artifacts, not existing results.

| Requirement (exact) | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Checked ingest and stable artifact identity | [P1.1a](sprints/01-artifact-lifecycle.md#p11a--checked-ingest-and-identity) | 1.1a.1–1.1a.3 | inode-swap fixture; identity tuple recorded per candidate; whole-file SHA only for complete sets | full-file read and hash need an authorized host and acquisition decision; header coverage is not completeness |
| Shard joins and tensor-level type truth | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.1 | synthetic mixed-type and label-disagreement fixtures; shard join failure tests | no owned shard set has been read whole; declared geometry is unverified |
| Absent component tables are declared dependencies, not inferred omissions | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.4 | DeepSeek 3-shard set with `engram_embd` absent and no proving manifest; 2/5 `engram_embd` set rejected as base; companion bind and missing-companion failure fixtures | no engram-containing DeepSeek manifest has been read; external pairing is unproven |
| One adapter contract and transactional load | [P1.1b](sprints/01-artifact-lifecycle.md#p11b--tensor-truth-adapters-and-transaction) | 1.1b.2, 1.1b.3 | GGUF/native view comparison; failure-injection test after staging | native container fields are header-inspected only; rollback cost unmeasured |
| Immutable prepared graph and request-owned state | [P1.2a](sprints/02-graph-state.md#p12a--immutable-model-state-and-operator-matching) | 1.2a.1 | two interleaved-session tests; error-drop test | no real graph state exists yet; recurrent/repeat state sizes are estimates |
| Explicit operator capability matching | [P1.2a](sprints/02-graph-state.md#p12a--immutable-model-state-and-operator-matching) | 1.2a.2, 1.2a.3 | capability registry test; unsupported-dtype negative test; admission rejection | operator set may initially refuse most mixed-type tensors; resource contract is P3.2a |
| Independent CPU oracle over two owned graphs | [P1.2b](sprints/02-graph-state.md#p12b--independent-oracle-and-two-graphs) | 1.2b.1–1.2b.3 | separate-path oracle; pinned-input comparison on primary and contrast graphs | oracle must be authored independently; contrast graph selection (Muse or Inkling) is open; no model may run until separately authorized |

## Gaps carried forward

- Whole-file identity, usable context and quality remain unproven for every candidate; P1 may only close a gap with a measured artifact, never with a header or a filename.
- P1.2 requires the P3.2a resource contract; without it, admission is a shape check, not a budget.
- No device, driver, tiering or performance work is in P1; those remain P4/P5 and separately gated.
- Muse versus Inkling for the contrast graph stays open until the adapter view comparison (P1.1b) shows which container exercises the contract with less special-casing.
- The DeepSeek 3-shard set's missing `engram_embd` tables and the 2/5 set's two engram tables remain an unproven dependency: a manifest must establish requirement and pairing; neither optionality nor scrap is assumed.
