# Historical branch reconciliation

These snapshots are historical, not current instructions or acceptance records. Use the [current handoff](../HANDOFF.md). The following exact revisions are merge ancestors; read an omitted artifact with `git show <revision>:<path>`. Do not run historical workflows or commands.

| Former work branch | Preserved tip | Resolution |
| --- | --- | --- |
| openspec-overnight | `ef99e8ec645046f6ed764c3ae829712014e2f67b` | Contained in automated-run. The old queue does not replace the live ledger. |
| openspec-automated-run | `2f48f3c70173b3ce40216c83735c348e43f1dfe4` | Retain inventory, ID mapping and test-binding research here. Current source verification, driver policy and wrapped builds supersede the legacy shell gate, including its lint exemption. |
| native-gates-and-bench | `70a7a78a3629cf75b69acdbb1d83a9d4b1caa8da` | Retain FFN studies, historical CPU measurements and the independent bank experiment. Wave 2 supersedes the first benchmark harness. Keep retired pack captures, old CI and the framework gitlink out of the active tree. |
| review-addenda-2026-12-25 | `fbc1e53bf6ae5bd12bcb63977f6bfd99446b9784` | Retain offline CLI and toolchain observations. Keep main's newer HTTP handling, recorder serialization, preflight doubles, exact-row acceptance rules and release line. See [release reconciliation](../releases/2026-12-26-windows-13-16.md). Old proposed records cannot revoke or grant acceptance. |
| queue-wave2 | `c82c1361f1205b29e785e840039473653795b25f` | Port scalar codecs, checked GGUF Q2_0 rows, scheduling, dense and shard prototypes, batching, speculation, bank experiments, tests and research. Keep main's Q5_0, open-handle inspection, Linux-only CUDA policy and modular discovery. Superseded driver workflow, old lane tests, legacy capture scripts and idle queue logs remain history only. |

The CPU prototypes are test tools, not serving backends. No qualification or speed claim transfers. The GGML tables and derived scalar codecs in `src/quant_codecs.rs` use the [GGML MIT license](../licenses/ggml-MIT.txt).
