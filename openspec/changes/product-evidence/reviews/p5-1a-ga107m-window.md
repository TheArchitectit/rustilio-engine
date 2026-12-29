# Independent review note — P5.1a GA107M driver-support window (PT-0014)

Submitted SHA reviewed: e1562a8516456dc1329f7966993262fba92f6f27 (second submission; the first review at 0fc1756 was rejected and its findings are applied).
Reviewer: pt0014-reviewer (independent agent; did not participate in the work).

VERDICT: ACCEPT

Findings
none (all seven findings from the 0fc1756 review are applied at e1562a8, and the re-scan found no regression):

- MAJOR subsystem leak — fixed: window record:344-345 now reads "a subsystem pair (reproduced here only as `<subsystem>`)". A repo-wide scan of added lines found no remaining subsystem pair, IP, MAC, home path or serial.
- MAJOR restore vs Sec. 11 / C12 contradiction — fixed: window record:190-199 now states the restore is deferred by the owner's direction, "not performed and not attempted," and explicitly reconciles the end state with decisions.md Sec. 11 and C12 ("no restore failure exists because no restore ran").
- MAJOR platform-gate overclaim — fixed: window record:346-349 now claims only "the features that were exercised were reached on this platform … the unexercised features stay `NOT_TESTED`"; the outcome row (line 42) now reads "all five have recorded results; the declared-features gate is mixed" with "six `NOT_TESTED`" spelled out.
- MINOR unlabelled field-report claims — fixed: window record:375 and 411-412 now prefix "open and mergeable" and the tip verification with `inspected`.
- MINOR unquoted teardown figure — fixed: the teardown-VRAM clause is removed (window record:168-171).
- MINOR `NOT_TESTED` owner/expiry — fixed: window record:311-314 states each row's owner and end-of-window expiry.
- MINOR early-cell head — fixed: early-cell note:4 now annotates the head as the note's opening head.

Re-verified and clean: outcome table agrees with its sections; quoted outputs remain plausible for their tools; fault/reset still disclaims stock-driver parity; the exec-bit commit 0fc1756 is still mode-only (both script blobs identical to main, shebangs present); no alternate-driver commit SHA, branch or snapshot is committed.

Summary for the ledger note

Independent re-review of PT-0014 (SL-0015, product-accelerator P5.1a) at e1562a8 returns ACCEPT. The resubmission applies all seven findings from the 0fc1756 review without introducing a regression: the PCI subsystem pair is redacted to `<subsystem>`, the deferred restore is reconciled with decisions.md Sec. 11 and safety-envelope.md C12 as an owner-directed deferral with no spurious "failed restore," the platform-and-subsystem gate claims only the features actually exercised and the outcome row labels the declared-features gate as mixed, the field-report state claims carry `inspected`, the unquoted teardown figure is dropped, the `NOT_TESTED` feature rows state owner and expiry, and the early-cell note dates its head as its opening head. A fresh added-line scan found no host/PCI/path/serial leak; the outcome table agrees with its sections; the fault/reset section still declines stock-driver parity; the exec-bit commit remains a clean mode-only change; and no alternate-driver commit SHA, branch or snapshot is committed. The slice ticks no task box and changes no cell row or HOLD, as required; the post-land auditor still owns any ticks.
