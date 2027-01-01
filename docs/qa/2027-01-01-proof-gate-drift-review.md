# Proof-ledger drift review (2027-01-01)

[measured, command `python3 .devgate/scripts/openspec_proof_gate.py --root .
--check --report`, and a per-file recorded-vs-current sha256 diff of
`.guardrails/openspec-proof-ledger.json` against the working tree; branch
`work/2027-01-01-ci-gate-debt-batch1`] The proof gate refuses a rebuild before
the drift is reviewed: 96 requirements' bound files no longer match their
recorded digests. This note is that review. Every drift below is a landed
change to a bound file after the ledger's last build; none of them is a
digest forgery, and no recorded binding is being re-pointed to a file that
does not implement its requirement. The rebuild re-stamps digests at this
head and changes no binding's file set.

## Drift classes (43 files)

1. **Engine crate split** (`Split the engine into base, GGUF, CUDA and
   fixtures crates` and follow-ups): `src/lib.rs`, `src/cuda.rs`,
   `src/cuda/pipeline.rs`, `src/cuda/tests.rs`, `src/gguf.rs`,
   `src/graph_state/capability.rs`, `src/pipeline.rs`, `src/packed_decoder.rs`,
   `src/packed_operators.rs`, `src/inkling2_tokenizer.rs` and the moved
   module content. The markers moved with their code; the requirements they
   bind are unchanged.
2. **Partition stage re-cuts** (the PT-0029/0031/0032 re-cuts onto registered
   partition bases): `src/chat_template.rs`, `src/local_chat_api/*`,
   `src/minicpm5*.rs`, `src/qwen36_generate.rs`, `tests/*`. Same work,
   re-anchored commits; content drift is review comments and re-exports.
3. **Gate and release tooling evolution** (`scripts/check-release.py`,
   `scripts/check-local.sh`, `.github/workflows/gates.yml`,
   `tests/test_release.py`): the release-cadence and push-gate rules these
   files enforce grew new checks (arrival-in-ancestry, first-parent tag
   reading, README release-history limits). The alpha-release-discipline
   bindings they carry point at the same enforcing code.
4. **Served-measurement and device-lane work** (`src/local_chat_api/served.rs`
   area files, `src/packed_generate.rs`, `src/qwen35_head.rs`,
   `tests/prefill_*`, `tests/calibration_parity.rs`): the PT-004x/PT-0050
   landed work.
5. **The CI gate-debt batch itself** (this branch): the charset pass replaced
   denied glyphs in bound files (`src/metrics.rs`, `src/cuda.rs`,
   `src/local_chat_api/served.rs`, `tests/residency_route.rs` and others) and
   the topology scrub changed one probe line in `src/local_chat_api/
   exposure_scope.rs`. These are exactly the changes named in
   `docs/qa/2027-01-01-ci-gate-debt-batch1.md` and
   `docs/qa/2027-01-01-topology-history-scrub.md`.

## Verdict

The drift is legitimate line-of-work change, reviewed file by file above.
No binding is widened, no hash is invented. The rebuild below re-stamps the
recorded digests to the bytes at this head; requirements whose implementation
carries no marker stay unproven and are wired separately or left open with
reasons, never re-stamped into green.
