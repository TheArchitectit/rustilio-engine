#!/usr/bin/env bash
# Historical notice only: the sprint 02 baseline harness as merged into the
# v0.1.0-alpha.18 tag captured host and device state by default and could
# swallow --run as a flag value. The real body is preserved in the merge parent
# and in tag v0.1.0-alpha.18; do not run it from this tree. This replacement
# makes no host or external calls, reads no arguments, writes no files and
# never succeeds: it prints one fixed NOT_RUN HOLD to stderr and exits 3.
printf '%s\n' 'NOT_RUN HOLD: historical nvdriver evidence script; execution is not dispatched (recover from the merge parent only)' >&2
exit 3
