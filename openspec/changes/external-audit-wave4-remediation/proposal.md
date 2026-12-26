# Proposal: external-audit-wave4-remediation

## Why

Wave 3 closed the audit's three live gate defects. The remaining findings
that are implementable without a device, a build or a network connection are
the artifact-continuity gap (AUD-03), the ungated glibc FFI plus heap use in
the dlopen interposer (AUD-07/AUD-12) and the one unpinned direct dependency
(AUD-10). Each is a real safety or supply-chain defect and each can land as
reviewed code now, with its validation honestly `NOT_RUN` while Cargo stays
paused.

## What changes

- `open_verified_pack` keeps the `File` it verified and every reuse check
  compares against that handle's identity `(dev, ino, len, ctime, ctime_nsec)`
  rather than a path re-open; reads are reopened from the verified inode via
  `/proc/self/fd` of the retained handle, so a path swap cannot redirect a
  verified read and a ctime-advancing same-size rewrite fails closed (a rewrite
  inside one coarse clock tick with mtime restored is not caught). The
  ctime-flake test gains the (dev, ino) path-swap control.
- The CUDA loader interposer and NVRTC discovery are compiled only on Linux
  (`target_os = "linux"`), with a `compile_error!` for the unsupported
  combination, and `interposed_open` no longer allocates on the CString path
  (fixed stack buffer, bounded alias rewrite).
- `libloading` is pinned `=0.9.1` to match `Cargo.lock` (0.9.1).

## What does not change

No device, driver, model or download action; no cargo/rustc run (page-cache
investigation); PR #4 is not merged or touched. Containerfile download-hash
pinning needs network access to the real artifacts and is left with a named
blocker, never invented hashes. MSRV (`rust-version`) stays with GAP-DRV-06's
owner question, and the `first_local_visit.rs` split stays its tracked debt.

## Addendum

The post-commit audit of 9423c4b confirmed the residual the adjudication
recorded — an in-place rewrite with mtime restored inside one coarse-timestamp
tick passes the open-time tuple. `addendum-verified-read.md` decides the fix
(a per-chunk digest table and a `VerifiedPack` factory reader that re-hashes
every served range), with the implementation rows in `tasks.md`.
