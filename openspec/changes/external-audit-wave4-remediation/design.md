# Design

## Artifact continuity: the handle is the trust anchor

`open_verified_pack` hashes the pack once at startup and records the tuple;
today every session re-opens by path and compares `(len, mtime, ctime, ctime_nsec)`.
Two holes follow: a path swap to a same-size inode inside one coarse clock tick
passes, and the read that follows a passing check is still a fresh path lookup.
Keeping the verified `File` fixes both. The check becomes handle-identity —
`(dev, ino, len, ctime, ctime_nsec)` of the retained handle against a *fresh*
metadata call on a re-opened path is exactly the operation that proves the path
still names the verified inode; the read then goes through a fresh open file
description of that inode (`/proc/self/fd` of the retained handle), so no path
lookup can substitute bytes after the check. `mtime` stays recorded
for the human-facing error but is no longer load-bearing.

The test table gains a same-size replacement-inode case exercised immediately
(it does not need a clock tick) and the in-place rewrite case, which relies on
`ctime` advancing on its own (no explicit tick is forced; timing-dependent on
coarse-timestamp filesystems); both must fail closed. A rewrite inside one
coarse clock tick with mtime restored is not caught.

## FFI portability: compile-time, not runtime

`RTLD_NEXT`, `dladdr` and `OsStrExt` are glibc/Linux facts. The modules are
gated `#[cfg(target_os = "linux")]` inside the `cuda` feature, and the
unsupported pairing gets a `compile_error!` naming it, so a non-Linux build
fails at compile time with a clear message instead of a link error.

`interposed_open` may be called by any library load in the process; allocating
inside it owes the allocator for the whole process. The alias rewrite moves to
a bounded stack buffer sized for the longest alias the table can produce, with
the existing fail-closed behaviour when the name does not fit.

## Supply chain: pin what the lock already resolves

`libloading = "=0.9.1"` matches the resolved `Cargo.lock` entry (0.9.1) with no version
movement. Containerfile hashes are not writable offline — an invented digest
is worse than a named blocker — so that row records `NOT_RUN` with the reason.

## Honesty under paused builds

Every Rust row's evidence is `inspected` plus the `NOT_RUN` label for the
cargo gate. No row leans on a run. The post-commit audit owns the ticks.
