# nvdriver lane — evidence bundle template

Copy this file into the run's evidence directory and fill every field from a
command or a log. Do not fill a field from memory. Mark any field you could not
read as `NOT_RUN` with the blocker; never write a plausible value.

## 1. Run identity

| Field | Value | Source |
| --- | --- | --- |
| Repository / branch | | `git remote -v`, `git rev-parse --abbrev-ref HEAD` |
| Commit SHA | | `git rev-parse HEAD` |
| Workflow run id / URL | | `gh run list` / Actions |
| Date and operator | | |
| Queue item / sprint | | `openspec/AUTOMATED-RUN-QUEUE.md` / sprint brief |

## 2. Host

| Field | Value | Source |
| --- | --- | --- |
| Hostname | | `hostname` |
| Kernel | | `uname -a` |
| Distribution | | `/etc/os-release` |
| GPU name and BDF | | `nvidia-smi -L`, `lspci -Dnns` |
| Compute capability | | `nvidia-smi --query-gpu=compute_cap --format=csv` |
| IOMMU group | | `readlink -f /sys/bus/pci/devices/<bdf>/iommu_group` |
| Secure Boot | | `mokutil --sb-state` (or "mokutil absent") |

## 3. Driver and userspace

| Field | Value | Source |
| --- | --- | --- |
| Kernel driver | proprietary / nvdriver | `cat /proc/driver/nvidia/version` |
| nvdriver commit | | `git -C <checkout> rev-parse HEAD` |
| Module path and SHA-256 | | `sha256sum nvidia_rs.ko` |
| Module version / srcversion | | `modinfo nvidia_rs.ko` |
| Module parameters | | `/sys/module/nvidia_rs/parameters/*` |
| Firmware file and SHA-256 | | `sha256sum gp10x.fw` |
| Stock userspace version | | `nvidia-smi --version`, package metadata |
| NVRTC version | | toolkit metadata / `libnvrtc` |
| CUDA driver version | | `cuDriverGetVersion` in the engine output or `nvidia-smi` |

## 4. Container / image

| Field | Value | Source |
| --- | --- | --- |
| Image reference and digest | | `podman inspect --format '{{.Id}}'` |
| Base image digest | | Containerfile ARG |
| Device nodes passed | | wrapper argv (redact tokens) |
| Read-only mounts | | wrapper argv |
| Podman socket | must be **none** | wrapper argv |

## 5. Command and result

| Field | Value |
| --- | --- |
| Exact command | `cargo run --locked --release --features cuda -- check-cuda 0` |
| Exit status | |
| Parity line present | `CUDA parity PASS` yes/no |
| Delta lines | paste from the log |
| Device execution occurred | yes / no |
| Negative test (`check-cuda 99`) | exit non-zero, no parity line yes/no |
| Negative test log | |

## 6. Evidence files

List every file in the bundle and its SHA-256 (the workflow's summary step, or
`sha256sum *`):

- `check-cuda.log`
- `check-cuda.rc`
- `negative.log`
- `gpu.txt`
- `nvidia-smi-q.xml`, `nvidia-smi-L.txt`
- `dmesg-tail.txt`
- `lsmod.txt`, `modinfo.txt`, `module-parameters.txt`
- `uname.txt`, `rustc.txt`
- `sha256sums.txt`

## 7. Labels and non-claims

- Every field above is **measured** (command + output) unless marked
  **inspected**, **inferred** or **NOT_RUN**.
- No field is a support claim. A green run names one tested cell: driver
  version, device, image and model path.
- If device code did not execute, hardware parity is `NOT_RUN` with a named
  owner; the job is not acceptance.

## 8. Acceptance

- [ ] 3/3 consecutive green runs on the pinned host.
- [ ] Exact `CUDA parity PASS` line and exit 0 in each.
- [ ] Negative test failed closed in each.
- [ ] Bundle complete and hashed.
- [ ] No retry was used to turn a red run green.

## 9. Sign-off

| Role | Name / session | Verdict |
| --- | --- | --- |
| Writer | | |
| Independent auditor | | |
| Lead | | |
