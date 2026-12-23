## 1. Evidence before implementation

- [x] Verify byte equality between the pinned first-party template, independent Strata fixture, and packed metadata.
- [x] Read the release-pinned frontend and no-tools prompt preparation path.
- [ ] Seal the scoped spec with independent review before acceptance.

## 2. Implement and verify

- [x] Add the typed state-free text prompt API without a second tokenizer or any API route wiring.
- [x] Build an independent pinned provider render and token fixture check, including ordinary, edge, and literal-control cases.
- [ ] Run `scripts/check-local.sh`, strict OpenSpec validation, raw tokenizer regression and the explicit candidate gate from the exact isolated tree.
- [ ] Record exact candidate hashes, scope, risks and rollback. No release while authorization or authenticated import is missing.
