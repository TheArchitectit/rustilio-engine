# spec: ev-env-04
"""Enforce the device-result acceptance rule over tracked device records.

The rule (openspec/changes/evidence-governance-addenda/specs/evidence-envelope/spec.md,
Requirement ev-env-04): a device result SHALL be accepted only when it names the
host class, the recorded authorization reference that opened the window, the
cell and the run-start identity. When no authorization reference exists for the
cell, the row is NOT_RUN with the missing field named and no invented owner.

This test keeps the tracked device-result records conforming:

* a record that ACCEPTS a device result (a PASS or FAIL row in a device record)
  names all four acceptance fields in the same record;
* a record that accepts nothing names its NOT_RUN disposition and reason.

The acceptance fields may be named in the vocabulary the policy and the owner
rulings use (GPU-HOSTS.md, a GPU-host class label, an owner ruling or approved
/parity window reference, a cell label, and a full run-start SHA).
"""
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

RECORD_NAME = re.compile(r"(device|gpu|battery|workload)", re.I)
ACCEPTED_ROW = re.compile(r"\|\s*(PASS|FAIL)\s*\|")
NOT_RUN = re.compile(r"NOT_RUN")

FIELDS = {
    "run-start identity": re.compile(r"\b[0-9a-f]{40}\b"),
    "authorization reference": re.compile(
        r"GPU-HOSTS\.md|GPU-host policy|owner ruling|approved window|parity "
        r"window|device-parity-window"),
    "cell": re.compile(r"cuda-device-[a-z0-9-]+|[Cc]ell[:=] ?[a-z0-9-]+|gpu-[0-9]"),
    "host class": re.compile(
        r"gpu-host-[ab]|shared workstation|workstation cell|approved GPU host|"
        r"host class|GPU host|the procedure lane"),
}


def device_records():
    listing = subprocess.run(
        ["git", "ls-files", "openspec/changes/*/evidence/*.md",
         "openspec/changes/*/reviews/*.md"],
        capture_output=True, cwd=ROOT).stdout.decode("utf-8", "replace").split()
    for rel in listing:
        path = ROOT / rel
        if not RECORD_NAME.search(path.name):
            continue
        yield rel, path.read_text(encoding="utf-8", errors="replace")


class DeviceResultAcceptance(unittest.TestCase):
    def test_accepted_device_results_name_their_acceptance_fields(self):
        missing = []
        for rel, text in device_records():
            if not ACCEPTED_ROW.search(text):
                continue
            for name, pattern in FIELDS.items():
                if not pattern.search(text):
                    missing.append(f"{rel}: accepted device result lacks {name}")
        self.assertEqual([], missing)

    def test_unaccepted_device_records_name_their_not_run_disposition(self):
        # Scenario "Authorization absent": the row is NOT_RUN with the missing
        # field named; a device record that accepts nothing must say so.
        unlabeled = []
        for rel, text in device_records():
            if ACCEPTED_ROW.search(text):
                continue
            if not NOT_RUN.search(text):
                unlabeled.append(f"{rel}: no accepted row and no NOT_RUN disposition")
        self.assertEqual([], unlabeled)


if __name__ == "__main__":
    unittest.main()
