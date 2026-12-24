# Tasks

## 1. Verifier seam

- [ ] Add a feature-gated block verify path on the SmolLM2 session with exact
      greedy prefix acceptance and bonus-token handling.
- [ ] Add KV snapshot/restore for a rejected suffix and prove no state change.
- [ ] Keep single-token `decode` behavior and default tests unchanged.

## 2. Zero-weight drafter

- [ ] Add deterministic prompt/suffix lookup with a bounded lookahead.
- [ ] Return zero proposals on no match and fall back to one token.

## 3. Exactness gate

- [ ] Fixed prompts: prose, copy/edit-heavy, and a no-match control.
- [ ] Require identical IDs, text and stop vs baseline and the independent
      oracle.
- [ ] EOS-in-draft, all-rejected, token cap and context cap cases.
- [ ] Same command passes with the draft path forced wrong (100% rejection).

## 4. Evidence

- [ ] Report accepted-length histogram, observed `E[N]`, verifier calls and
      parameter bytes per emitted token.
- [ ] Report raw wall samples separately from traffic; state the host, thread
      count and cache caveat.
- [ ] Record a negative or flat result without changing thresholds.
