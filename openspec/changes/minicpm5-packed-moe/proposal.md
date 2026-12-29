# Bind MiniCPM5-15B-A2.5B and verify its routed experts on CPU

Add a third release-listed architecture to the shared GGUF path. Use the exact
openbmb pack pinned at commit `b88a7997e986940c7c55bb6f584ff73d2322ae66`
(`MiniCPM5-15B-A2.5B-Q4_K_M.gguf`, 9,115,883,936 bytes, LFS SHA-256
`658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`) and verify
one complete routed transform from its real packed ranges. Do not provide a
session or claim end-to-end model support.
