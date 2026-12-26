# Traceability

No requirement changes; this wave implements safety and supply-chain findings
the external audit raised. Ticks and this record are owned by the post-commit
audit of 9423c4b.

| Finding | Artifact | Change | Evidence |
| --- | --- | --- | --- |
| AUD-03 | `src/local_chat_api.rs` | verified handle retained; tuple + path dev/inode check; reads are a fresh open file description of the verified inode via `/proc/self/fd` of the retained handle, never a path re-resolve | inspected; cargo `NOT_RUN` |
| AUD-03 | `src/local_chat_api.rs` tests | replacement-inode case | inspected; cargo `NOT_RUN` |
| AUD-07 | `src/lib.rs`, `src/cuda_soname.rs`, `src/nvrtc_compat/mod.rs` | Linux-only compilation with named `compile_error!` | inspected; cargo `NOT_RUN` |
| AUD-12 | `src/cuda_soname.rs` | allocation-free `interposed_open` | inspected; cargo `NOT_RUN` |
| AUD-10 | `Cargo.toml` | `libloading = "=0.9.1"` (resolved lock entry) | inspected (`Cargo.lock`) |
| AUD-10 | `ops/ci/fleet-image/Containerfile` | hash pinning `NOT_RUN` (no network, no invented digests) | NOT_RUN |
| AUD-10 | `Cargo.toml` `rust-version` | deferred to GAP-DRV-06 owner question | inspected |

## Named gaps

- `same-tick-inplace-rewrite-not-caught` (open): the identity check is
  metadata at open time, so an in-place rewrite with mtime restored inside one
  coarse-timestamp tick leaves the tuple equal and is not detected; only
  ctime-advancing rewrites fail closed. Recorded in the adjudication before
  this wave. The correct fix changes the read contract (a verified-read
  wrapper or per-open content verification) and is an open question, not
  implemented here.
- `procfs-required-for-pack-reopen` (documented): the read reopen uses
  `/proc/self/fd`, so it needs procfs mounted; it fails closed with a
  `Backend` error elsewhere rather than falling back to a path open.
- `interposer-real-dlopen-hygiene` (recorded): the `real_dlopen` SAFETY
  comments and typed `transmute` are a behavior-neutral cleanup carried in the
  same hunk as AUD-07/AUD-12.
