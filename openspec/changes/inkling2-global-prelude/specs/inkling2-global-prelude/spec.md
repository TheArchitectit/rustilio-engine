## ADDED Requirements

### Requirement: Exact packed global attention boundary
<!-- id: inkling2-global-prelude-01 -->
The six-layer Inkling prelude SHALL validate and use the global layer-five tensor layout: three learned depth queries, separate normalization, dynamic head taps, causal global KV, zero relative bias outside its extent and position scaling.

#### Scenario: First global layer on actual causal input
- **WHEN** exact packed weights process the previously verified five static layers followed by physical layer five
- **THEN** dynamic tap values, attention, value convolution and the complete prelude hidden state agree with an independent reference within the unchanged static prelude tolerance
- **AND** the isolated key convolution given the same preceding independent activations also satisfies that bound; any strict end-to-end key-convolution comparison outside the bound is reported unadjusted and must be accounted for by measured BF16 history rounding crossings

#### Scenario: Global span crosses static extent
- **WHEN** a controlled diagnostic includes a key farther than the relative bias extent
- **THEN** the key remains eligible in global attention, relative contribution is zero and no new cache state is committed on a late failure
