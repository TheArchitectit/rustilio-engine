# Sprint 01: raw text and bytes

1. Cross-check pinned Strata's Python reference with the real packed token tables and first-party JSON.
2. Add the immutable artifact-bound raw and explicit control-aware API and byte decoder. Preserve the shared Rust `Token` type.
3. Compare both encode modes and full token-byte digest against the independently executed tag and cover unknown/invalid IDs and corrupt artifacts.
4. Run strict OpenSpec, full local checks, and the exact provider proof in a clean candidate tree. Stop before publishing unless the cumulative import gate has passed and all standing holds are honored.
