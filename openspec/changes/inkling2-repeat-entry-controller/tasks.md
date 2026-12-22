## 1. Separate operator proof at the first repeat entry

- [x] Resolve pinned cross-pass bank order, message order, tensor shape and controller equation.
- [x] Independently replay the exact publicly pinned controller ranges.
- [x] Verify real previous-pass messages and Q/K/V transforms, with the MLP test input identified separately.
- [x] Keep complete repeated layer execution and cache transaction proof outside this operator cut.
