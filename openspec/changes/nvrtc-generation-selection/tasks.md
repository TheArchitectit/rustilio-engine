# Tasks

- [ ] Add direct NVRTC loading with a fixed C-API surface and RAII program cleanup. (`src/nvrtc_compat/mod.rs`)
- [ ] Discover versioned libraries, honor `RUSTILIO_NVRTC`, order newest-first. (`src/nvrtc_compat/discovery.rs`)
- [ ] Try compiled PTX against the device and report the selected version. (`select` in `src/nvrtc_compat/mod.rs`; `nvrtc=<major>.<minor>` in `src/cuda.rs`) — implementation only; the device exercise is the unchecked proof below.
- [ ] Unit-test name parsing, ordering and dedup. (`#[cfg(test)]` in `src/nvrtc_compat/mod.rs`, run by `cargo test --locked`)
- [ ] Prove plain `cargo run check-cuda 0` on the mixed-toolkit host. Out-of-envelope history (bare-metal desktop, no waiver); no in-envelope evidence.
- [ ] Prove the forced nvdriver assertion still fails closed. Out-of-envelope history (host-run negative, bare-metal desktop, no waiver).
- [ ] Record the measured cell in `docs/qa/`. The 2026-12-24 record exists but is out-of-envelope bare-metal history and supports no envelope-gated claim.
