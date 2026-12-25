# Tasks

- [ ] Add direct NVRTC loading with a fixed C-API surface and RAII program cleanup.
- [ ] Discover versioned libraries, honor `RUSTILIO_NVRTC`, order newest-first.
- [ ] Try compiled PTX against the device and report the selected version.
- [ ] Unit-test name parsing, ordering and dedup.
- [ ] Prove plain `cargo run check-cuda 0` on the mixed-toolkit host.
- [ ] Prove the forced nvdriver assertion still fails closed.
- [ ] Record the measured cell in `docs/qa/`.
