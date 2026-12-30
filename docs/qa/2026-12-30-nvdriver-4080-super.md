# Supervised nvdriver fixture-parity check — RTX 4080 SUPER

**Date:** 2026-12-30 UTC
**Class:** supervised fixture-parity device-lane check. **Not a P5 qualification.**
It feeds no P5 row and grants no support claim. Hardware and the alternate
driver remain on HOLD until separately approved.

## Source identities

- Engine: `origin/main` `26160708f2ce1e0a58905dd17a5cf1ac50ca6085`.
- Toolchain: current stable, `rustc/cargo 1.101.0 (4fe83d837 2026-12-22)`.
- nvdriver run-start and handoff gate (provenance, not a pin):

```text
PASS nvdriver master b233644617b31d10f5bbc52dbf362c006fa00bce up to date
```

```text
PASS nvdriver master b233644617b31d10f5bbc52dbf362c006fa00bce matches expected b233644617b31d10f5bbc52dbf362c006fa00bce
```

- Built and loaded module identifies as nvdriver 0.5.0.
- GPU: NVIDIA AD103 RTX 4080 SUPER, `sm_89`, one GPU.
- Userspace: stock 580.196.07 `libcuda.so`, NVRTC 12.4.

## Setup

The host boots through a USB TX prime loader that unlocks the Ada PLM selectors
and chainloads the distribution. Boot policy blacklists nouveau and the stock
nvidia modules, loads `nvidia_rs`, and binds `/dev/nvidia*` through the
`nvdriver-devnodes` unit. A manual trial requires the full PCI BDF; the short
form loaded the module but owned no GPU.

## Command and result

```sh
cargo build --locked --release --features cuda,gguf
LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu ./target/release/rustilio-engine check-cuda 0
```

Two consecutive runs after the autoload reboot:

```text
CUDA device 0: NVIDIA GeForce RTX 4080 SUPER, sm_89, driver=nvdriver (proc_version), nvrtc=12.4
CUDA parity PASS (atol=0.00001, rtol=0.00001)
```

Exit 0 both times. Every matvec, workspace and fixture delta was exactly
`0.00000000e0`, including contextual `[1,0]→[2]` and `[2,0]→[1]`.

## Rollback

The prior module set and trial modprobe policy are retained off-tree. Removing
the blacklist and modules-load entries restores the stock driver on the next
boot.

## Not claimed

No P5 stock or alternate qualification, no model execution, no throughput, no
sustained run, no other GPU or driver release, no display/desktop, no
cross-credit. This record covers one supervised fixture check at the identities
above only.
