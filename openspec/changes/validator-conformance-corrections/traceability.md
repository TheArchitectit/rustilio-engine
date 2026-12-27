# Traceability: validator-conformance corrections

No requirement of this package is added, removed or restated. The package's
work items map to findings, not requirements.

| Finding | Source | Task | Evidence surface |
| --- | --- | --- | --- |
| 39 × `## Closure` not carried by archive | pinned 1.14.3 `openspec validate --all --strict` | 1.1–1.3 | the validator's warning count; `implementation_audit.py` counts |
| 34 × requirement text > 500 characters | same run | 2.1–2.2 | the validator's warning count; the touched-title list |
| 3 × file over hard line limit | `regression` gate size summary | 3.1–3.3 | the size summary line; cargo test output |
| 4 × MODIFIED without target spec | same run (INFO) | 4.1 | the INFO lines resolved or recorded |
| validation measured on unpinned CLI | local `openspec --version` 1.13.2 vs contract 1.14.3 | 5.1–5.3 | evidence lines naming 1.14.3 |

Requirements that merely BEAR the edits (their closure rows move, their examples
move to scenarios) keep their ids, SHALL text and states byte-for-byte; their
own traceability lives in their owning packages and is not restated here.
