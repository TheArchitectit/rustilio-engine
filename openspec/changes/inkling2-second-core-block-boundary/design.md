# Design

The physical layer-12 attention query is static and uses three entries: the embedding, saved layer-5 output, and current layer-11 output. The block boundary saves the incoming layer-11 state rather than adding it to the attention branch. The separate MLP query uses the embedding, layer-5 output, saved layer-11 output, and the attention branch. For layers 13–16 both queries retain the layer-11 output in the bank and attention adds to the running residual again. Stage all seventeen visits before committing the token. The first-pass limit prevents any repeat-pass controller reads.
