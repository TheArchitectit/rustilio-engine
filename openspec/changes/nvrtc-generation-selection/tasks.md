# Tasks

- [x] Add direct NVRTC loading with a fixed C-API surface and RAII program cleanup.
- [x] Discover versioned libraries, honor `RUSTILIO_NVRTC`, order newest-first.
- [x] Try compiled PTX against the device and report the selected version.
- [x] Unit-test name parsing, ordering and dedup.
- [x] Prove plain `cargo run check-cuda 0` on the mixed-toolkit host.
- [x] Prove the forced nvdriver assertion still fails closed.
- [x] Record the measured cell in `docs/qa/`.
