#!/usr/bin/env bash
# spec: evidence-order-01
# Run before any check sequence: tests, gates, a build, a device or model run.
# Refuses to continue while the work exists only in this checkout. A check
# on local-only work cannot be reproduced, and the work can be lost with the
# checkout. Fix the finding (commit and push), then run the checks.
#
# Exit 0: every local commit is on its remote and the checkout is clean.
# Exit 1: local-only work; the gate names it.
# Exit 2: the checkout or its remotes could not be read.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

python3 -B scripts/check-pushed.py
