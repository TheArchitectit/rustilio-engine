# First local client-facing Qwen3.6 text chat contract

Expose a verified answer-only, non-streaming slice of Strata's pinned `/v1/chat/completions` shape using the existing packed Qwen3.6 CPU prepared/session runtime. Exercise the response over a real loopback HTTP socket. Do not deploy or claim the full upstream service contract.
