## Decision

Keep layer 18 and layer 19 as separate typed entry points sharing a private coda visit implementation for the MLP and commit stages. Layer 19 adds its old current row after attention and uses the existing bank for both mixes; it does not publish a new bank snapshot. The two causal visits own separate state. Validate the interior stage on oracle-controlled input and connected to the actual Rust coda-entry outputs for the same controlled initial states.
