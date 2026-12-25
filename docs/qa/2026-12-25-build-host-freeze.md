# Incident: build-host hard freeze and 4-hour outage

**Date:** 2026-12-24 20:56 UTC → 2026-12-25 00:54 UTC
**Host:** build-host, Ubuntu, kernel 7.0.0-43-generic, RTX 4080 SUPER
**Impact:** GPU dev host unavailable; no remote power path; manual power cycle needed.

## Timeline

- 20:56:47 UTC: previous SSH session 178 closes normally.
- 20:56:50 UTC: session 179 is accepted and opened.
- 20:56:51 UTC: journal's last line. No shutdown target, no panic, no OOM.
- 20:56–00:54 UTC: ICMP and TCP :22/:443 accept, but no SSH banner and
  no TLS service response. A guarded `ssh reboot` never executed.
- 00:54:48 UTC: power cycle by the owner; fresh boot.

## Evidence

- **No OOM:** kernel and systemd-oomd logs contain no OOM kill around the
  freeze. Strata's "out of memory" strings are its own advisory text from
  earlier days, not kernel events.
- **No shutdown/panic record:** previous-boot journal ends abruptly.
- **No pstore:** `/sys/fs/pstore` empty; `/var/crash` has only older crashes
  (ptxas Dec 22, systemd Dec 19).
- **GPU:** Xid 31 MMU faults occurred on Dec 21 under Strata; none near the
  freeze.
- **Storage:** root on LVM/ext4 `nvme0`; `/tmp` and `/mnt/data2` on `nvme1n1p1`
  (90% used). No NVMe timeout/I/O error in the previous boot. SMART was not
  captured (nvme-cli absent).
- **Crash loop:** the user unit `devgate-runner-da.service` restarted **32,966**
  times, each cycle creating/removing a podman container every ~12 s. It
  reports `activating (auto-restart)` and is not required for engine work.
- **Trigger window:** model scans and one `inspect-gguf` on a 16.9 GB file ran
  shortly before the freeze. No kernel OOM or I/O error ties the freeze to them.

## Conclusion

The freeze is an unattributed hard hang: userspace stopped executing while the
kernel still answered ICMP. There is no in-guest evidence of OOM, panic, disk
timeout, thermal event or GPU fault. The crash-looping runner is a real defect
and continuous resource churn, but not proven as the trigger.

## Required follow-up

1. Enable a systemd hardware watchdog (`RuntimeWatchdogSec`, `RebootWatchdogSec`)
   so a userspace stall produces a reset without a person.
2. Add an out-of-band power path (switched PDU) or BMC before any further
   unattended GPU work.
3. Alert on systemd restart counters above a small threshold; 32,966 restarts
   went unnoticed.
4. Repair or disable `devgate-runner-da.service`.
5. Capture SMART on both NVMe devices and enable persistent kernel crash dumps.

## What is not claimed

No root cause. No hardware replacement. No proof the scans caused it.
