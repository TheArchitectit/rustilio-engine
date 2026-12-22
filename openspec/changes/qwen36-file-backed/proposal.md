# Indexed Qwen3.6 memory plan and bounded file-backed CPU prefix

Report exact encoded extents and scoped decoded memory from the pinned GGUF index. Add a CPU prefix option which keeps packed mixer projections on the indexed file and reads a bounded tile when needed. Use the exact four-block oracle as the regression. Do not claim complete-weight physical residency, general GPU support or full-model performance.
