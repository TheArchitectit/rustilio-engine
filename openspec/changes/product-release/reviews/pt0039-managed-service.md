# PT-0039 independent review: installer and managed service

Reviewer session: `ses_d34f974f0ffeL0rvf57WQVsiXO` (independent; did not
write the implementation). The accepted commit is the submitted tip recorded
in the claim ledger.

## Review history

- `98882de` — first review. Two blocking defects: an absent `RUSTILIO_PORT`
  could shift the launch arguments onto a default port, and a quoted port was
  not stripped by the health check. Rejected.
- `b504a7f` — re-review. The unit now refuses missing or invalid model,
  tokenizer, port, device and context by name; the installer and status script
  read the same environment file; first install leaves the service stopped;
  same-version reinstall renames the binary; the stale-process guard matches
  `/proc/<pid>/exe` under the versioned prefix. Passed.
- `f11f8df` — merge and evidence review. The dated README status line and the
  evidence link were missing, and one sentence overstated Q4_0 prefill.
  Rejected; both are corrected in the submitted tip.

## Verification at the submitted tip

- Installer, tracker and gate-wiring suites: 27 passed, 119 subtests.
- Installer tests cover versioned install, link, config preservation, missing
  binary, `--no-service`, quoted port, paths with spaces, missing port, first
  install and same-version reinstall.
- `bash -n` on both shell scripts; `systemd-analyze --user verify` on the unit.
- On the laptop user manager, a path with a space was passed as one argument
  and an empty port was refused with the named error.
- `openspec validate --all --strict`: 64 passed, 0 failed;
  `check-openspec-sync`: OK; checksums regenerated.
- The evidence record carries the KV/context matrix, the alternating 2K/32K
  check, the negative prefill-chunk result and the caveated published
  comparison. No device qualification or product speed claim is made.

REVIEW PASS — fit to land at the submitted tip.