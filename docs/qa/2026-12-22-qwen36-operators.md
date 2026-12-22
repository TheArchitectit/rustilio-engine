# Local acceptance: Qwen3.6 stateful CPU mixers

- Exact object and QA procedure: [Qwen3.6 operators](../qwen36-operators.md).
- Model reference: same exact GGUF object as [Drop 05](2026-12-22-qwen36-gguf.md). Rust CPU execution and independent NumPy FP64 results agree on all 43,128 reported comparisons within their bound. Maximum across both outputs was 7.15255737e-7; the largest compared cache error was 9.05990601e-6 on a rotated key.
- Session isolation, wrong layers (including the separate MTP layer), reads outside the pinned ranges, input rejection, configured context bounds, and output-backend failure were exercised locally. Neither the test nor the CPU component changes the existing CLI model path.
- Local acceptance only. Actual CUDA, end-to-end Qwen3.6, central DevGate and RedEye have not been run.
