# GPU hosts: availability policy (2027-01-01)

[owner ruling, recorded 2027-01-01] The owner named the two GPU hosts and the
rule that follows from them. Host identities are not written in this
repository: they live in the gitignored local file `infra-local.gpu-hosts` and
in the private denylist, and tracked text names them `[gpu-host-a]` and
`[gpu-host-b]` only. The topology gate enforces the tracked side.

## The rule

1. **The GPU hosts are `[gpu-host-a]` and `[gpu-host-b]`.** Device work runs
   on these machines. `[gpu-host-a]` is the single-GPU qualification cell
   (the `cuda-device-minicpm5` lane's host); `[gpu-host-b]` is the second
   online GPU host, suited to fixture-class and smaller-graph checks.
2. **While either host is online, a hardware refusal is not possible.** A
   device row MAY NOT be recorded NOT_RUN for missing hardware when either
   host answers: the run must be dispatched. NOT_RUN-for-hardware is
   legitimate only when BOTH hosts are unreachable, and then the row must
   name which host was checked, when, and what was unreachable.
3. **The names never enter the public repository.** The gitignored local file
   is the only tracked-tree-adjacent place they live; the private denylist
   (infra-info) is the backstop that refuses them at commit time.

## Consequences recorded at adoption

- The device rows that were held as `NOT_RUN` on hardware grounds
  (`LQ-026`, `LQ-027`, the served-request row, the product-accelerator
  device family) are no longer held by hardware. They are held only until
  their runs execute on the cells, which starts at adoption.
- The cell name `cuda-device-minicpm5` is not an identity and is safe to
  write; the machine names are not.

## Status of the hosts at adoption

[measured 2027-01-01, `nvidia-smi` over ssh to each host from the operator
host; names withheld] Both hosts answered. `[gpu-host-a]` reported one
RTX 4080 SUPER (16 GB) with a model store containing the pinned MiniCPM5
pack area and the Muse-Glimmer 30B quant set; `[gpu-host-b]` reported one
RTX 3050 Ti Laptop GPU (4 GB). Neither host is a reason for a refusal.
