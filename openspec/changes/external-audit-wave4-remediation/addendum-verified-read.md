# Addendum: verified-read binding for AUD-03

## Why

The 9423c4b implementation keeps the verified `File` and serves each read as
a fresh open file description of the verified inode, so a path swap can no
longer redirect a read. One residual remains, recorded in
`docs/review-2026/external-audit-adjudication-2026-12-26.md` and named in
`traceability.md` as `same-tick-inplace-rewrite-not-caught`: the reuse check
is open-time metadata, so an in-place rewrite with its mtime restored inside
one coarse-timestamp tick leaves `(dev, ino, len, mtime, ctime, ctime_nsec)`
equal and the tampered bytes are served. The adjudication's own honest fix —
"keep the verified fd and read by pread" — moved the bytes to the verified
inode but did not bind the bytes themselves to the startup hash.

## Decision: verify the bytes that are served

The startup pass computes a per-chunk SHA-256 table over the pack in the same
read that computes the whole-file digest. The factory returns a `VerifiedPack`
reader instead of a bare `File`; every `Read` serves only bytes whose covering
chunk digests were just re-hashed on the verified descriptor, and a mismatch is
`io::ErrorKind::InvalidData` with the existing "the verified artifact file
changed" message (fail-closed, never a fallback path open).

Alternatives rejected:

- Per-open whole-file re-hash: correct, but O(pack) per session before the
  first token. The chunk table prices verification at O(bytes read), which is
  bounded by the consumer's own use.
- Coarse-timestamp detection and refusal: there is no portable, honest way to
  prove a filesystem's ctime granularity, and refusing to serve would break
  every correct deployment. Byte verification needs no filesystem assumption.
- Cache-until-session-end chunk verification: the cache would reopen the same
  window after the first touch, so it is not a fix.

## Contract

`FileBackedQwen36::prepare` takes `F: Fn() -> Result<R>, R: Read + Seek` and
documents independent cursors over the indexed object; `VerifiedPack` is a
`Read + Seek` reader over the verified inode (its cursor is a private offset,
reads go through `pread`), so the consumer is unchanged. `open_verified_pack`
keeps its open-time tuple and path dev/inode checks as the cheap first line,
then hands out a `VerifiedPack`.

Cost: each read re-reads and re-hashes its whole covering 1 MiB chunks
(typically in page cache), so a sub-chunk read costs up to one chunk of
hashing per call, not one extra pass over the served bytes. It is documented
here rather than hidden.

## Boundary

- The procfs dependency of the reopen is unchanged and documented as the
  `procfs-required-for-pack-reopen` gap.
- No requirement changes; evidence is inspected, cargo `NOT_RUN` while builds
  are paused.
- Bytes the consumer reads through the reader are bound to the startup hash.
  One consumer read is not: the GGUF header/index prefix (up to the 32 MiB
  `MAX_HEADER_BYTES`) is parsed from the retained handle via
  `VerifiedPack::file`, not through the reader, so that prefix is consumed
  without a chunk re-hash — a residual left open.

## Evidence

Unit tests in the new module drive the read-time refusal directly (no clock
assumption): a table is scanned over a temporary pack, the pack is rewritten
in place with the same size, and `read` returns `InvalidData`. The pack's own
test keeps the open-time cases (wrong digest, wrong size, path swap) and
accepts fail-closed at either the factory or the read for the in-place case.
