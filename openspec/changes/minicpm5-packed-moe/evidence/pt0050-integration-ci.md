# PT-0050 — integration checks pending

[Inspected] Pre-run record, 2027-01-01. Proposed code and scope merge: `4b1022febe626a1cb71a2e641b90568b06b7063f`. A pushed work branch is not acceptance. This record does not replace the historical device measurements.

| Check | State | Blocker | Owner | Revisit |
| --- | --- | --- | --- | --- |
| Main CPU gates and topology | NOT_RUN | Awaiting reviewed integration SHA | CI lead | 2027-01-02 |
| LQ-026 and LQ-027 | NOT_RUN | No run of this revision on the approved cell | PT-0050 device owner | 2027-01-02 |
| Served request and SSD attribution | NOT_RUN | Requires approved device run and oracle comparison on the same revision | PT-0050 device owner | 2027-01-02 |

[Measured] Earlier branch run [53141137154](https://github.com/TheArchitectit/rustilio-engine/actions/runs/53141137154) at `70356769a5d7211725f20d17880100b151770cd3` failed: 25 OK, 6 FAIL, 1 NOT_RUN. It is not the merged revision. [Branch run 53143477524](https://github.com/TheArchitectit/rustilio-engine/actions/runs/53143477524) covers the proposed scope merge, not main. Follow up with exact run IDs, tested revisions, exit status and measured rows. No release or GPU support claim.
