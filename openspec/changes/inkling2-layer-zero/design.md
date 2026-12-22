# Design

For physical layer zero the embedding becomes the first depth residual bank entry. The post-attention branch is the current shell. RMS-normalize those two states, use the learned residual query for a scaled two-entry softmax and mix the normalized states, apply MLP RMSNorm and run the scaled NVFP4 router/experts. The post-MLP four-tap convolution mixes current expert output and three BF16-stored lags. The residual added to that branch is the post-attention branch, not the embedding directly. Stage all persistent attention and MLP state until output checks finish.
