# Install the engine as a managed user service

The installer puts one engine binary in a versioned prefix, links it onto the
user path, writes the configuration files once, and runs the engine as a
`systemd --user` service. The service owns the listener, so a stale process
from an earlier run cannot hold the port.

## Build

```sh
cargo build --release --locked --features served-reference-path
```

## Install

```sh
scripts/install-engine.sh
```

The installer:

1. copies `target/release/rustilio-engine` to
   `~/.local/lib/rustilio/<version>/rustilio-engine` (written beside the
   destination and renamed, so re-installing the running version is safe);
2. links `~/.local/bin/rustilio-engine` to that version;
3. writes `~/.config/rustilio/engine.env` and
   `~/.config/rustilio/chat.json` if they do not exist;
4. writes `~/.config/systemd/user/rustilio-engine.service` and enables it;
5. on a first install, leaves the service stopped until the operator has
   edited the two configuration files;
6. on a later run, checks that the model, tokenizer, port, device and context
   are present and valid, starts the service, and waits for
   `http://127.0.0.1:<port>/v1/models` to answer. If it does not, the link is
   rolled back to the previous version and the service is restarted.

A missing or invalid setting is named and the service is not started. The
unit repeats the checks, so a direct `systemctl --user start` cannot shift the
launch arguments onto a default port.

A second run with the same or a newer version keeps the operator's
`engine.env` and `chat.json` unchanged, links the new binary and leaves the
previous version directory in place. Use `--version NAME` to choose the
prefix name, `--prefix DIR` to choose the prefix root, and `--no-service` to
write files without touching the service manager.

## Configuration

`~/.config/rustilio/engine.env` names the artifact and the listener:

| Setting | Meaning |
| --- | --- |
| `RUSTILIO_MODEL` | absolute path to the GGUF file |
| `RUSTILIO_TOKENIZER` | absolute path to `tokenizer.json` |
| `RUSTILIO_PORT` | loopback port, required; the example uses 8090 |
| `RUSTILIO_DEVICE` | device index, required; the example uses 0 |
| `RUSTILIO_CLI_CONTEXT` | fallback context for the launch argument, required |

`~/.config/rustilio/chat.json` is the endpoint's own settings file. The
service points `RUSTILIO_CHAT_SETTINGS` at it and restarts to apply a change:

| Field | Meaning |
| --- | --- |
| `context` | session context in tokens |
| `max_new` | default completion budget for one request |
| `kv_type` | KV cache type: `F16`, `Q8_0`, `Q5_1`, `Q5_0`, `Q4_1`, `Q4_0` |
| `decode_kernel` | `auto`, `fused` or `split`; `auto` uses the VRAM policy |
| `prefill_kernel` | `auto`, `fused` or `split`; `auto` uses the VRAM policy |
| `q6k_chunks` | Q6_K slice count, `0` for the kernel default or `1`–`32` |
| `ssd_path` | optional file-backed SSD tier path; empty disables the tier |
| `ssd_bytes` | SSD tier byte ceiling; required and positive with `ssd_path` |

An explicit `kv_type`, `decode_kernel`, `prefill_kernel` or `q6k_chunks` is
never changed by the automatic policy. The policy only resolves `auto` (and
`q6k_chunks: 0`) from the device's VRAM. Decode `auto` uses the fused kernel
below 3 GiB and the split kernel at 3 GiB and above; the measured 3.61 GiB
laptop cell is in the split range. Prefill `auto` keeps the split path. The
threshold is a policy boundary, not a claim about unmeasured cards.
Environment overrides are `RUSTILIO_CHAT_KV_TYPE`,
`RUSTILIO_CHAT_DECODE_KERNEL`, `RUSTILIO_CHAT_PREFILL_KERNEL` and
`RUSTILIO_CHAT_Q6K_CHUNKS`.

The environment can override the JSON file with `RUSTILIO_CHAT_CONTEXT`,
`RUSTILIO_CHAT_MAX_NEW`, `RUSTILIO_CHAT_KV_TYPE`,
`RUSTILIO_CHAT_DECODE_KERNEL`, `RUSTILIO_CHAT_PREFILL_KERNEL`,
`RUSTILIO_CHAT_Q6K_CHUNKS`, `RUSTILIO_CHAT_SSD_PATH` and
`RUSTILIO_CHAT_SSD_BYTES`; the launch argument is the last resort. The
lower-level `RUSTILIO_Q6K_DECODE`, `RUSTILIO_Q6K_PREFILL` and
`RUSTILIO_Q6K_CHUNKS` variables are a CUDA-backend override: a non-`auto`
kernel or nonzero chunk count there wins over both the file and the
`RUSTILIO_CHAT_*` layer, while `auto` and `0` leave the settings value in
place. The file is read once at launch, so edit it and run
`systemctl --user restart rustilio-engine`.

## Web settings

The CUDA listener serves a loopback-only settings page at
`http://127.0.0.1:8090/settings` (replace the port with `RUSTILIO_PORT`). It
lists every setting the listener reads with its effective value and
provenance, validates a change with the same rules as the file, and writes
`chat.json` atomically. A
save reports `restart_required`; run
`systemctl --user restart rustilio-engine` to apply it. The page is not
available on a non-loopback exposure, and the chat routes keep their existing
non-browser guard.

The page uses `GET /settings/api` for the effective document and
`PUT /settings/api` (or `POST`) with a complete JSON document to save. The
SSD tier is disabled by default; set both `ssd_path` and a positive
`ssd_bytes` to enable it. A save with only one of the two is refused.

A request with a foreign `Host` or `Origin` is refused and leaves the file
unchanged. The response names the changed keys and whether a restart is
required; an environment override is reported because it shadows the file.

## Operate

```sh
systemctl --user status rustilio-engine
systemctl --user restart rustilio-engine
systemctl --user stop rustilio-engine
journalctl --user -u rustilio-engine -f
scripts/rustilio-engine-status.sh
```

The service is a user service: it needs no root and no reboot. It stops the
previous instance before starting, so a stale process from an earlier
version cannot hold the port. A process started outside the service from the
same prefix is stopped by the installer; a process from elsewhere that holds
the port makes the service fail, and `journalctl --user -u
rustilio-engine` names the failure rather than starting a second listener.

## Remove

```sh
systemctl --user disable --now rustilio-engine
rm -f ~/.local/bin/rustilio-engine ~/.config/systemd/user/rustilio-engine.service
```

The versioned directories under `~/.local/lib/rustilio` and the
configuration under `~/.config/rustilio` are left in place.
