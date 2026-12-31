# mxl-audio-cross

MXL Audio Matrix: a crosspoint for audio on MXL. It reads MXL audio flows and writes new ones, built from chosen channels of the inputs. It never mixes. Every input is an NMOS receiver, every output an NMOS sender.

## Status

- **v0.1.0:** WebUI demo on simulated data.
- **This branch (`feat/backend-core`):** backend core. The routing engine and the state model are done. The HTTP API, NMOS (IS-04, IS-05) and the MXL binding are in progress or open. See `IMPLEMENTATION_PLAN.md` for the honest state per milestone.
- Not yet tested against a real MXL domain or a real NMOS registry. The colleague who runs the MXL platform does that once a first version exists.

## Why

A console such as the Fairlight takes one 16-channel AES67 stream, but the signals come from many places. The cross builds that 16-channel stream from channels of several MXL flows. Other formats reach MXL through the gateways (ST 2110, ALSA).

## Quick start

```sh
docker run --rm --user 1000:1000 --read-only \
  -v mxl-audio-cross-config:/config \
  -v /dev/shm/mxl:/dev/shm/mxl \
  -e WEB_PORT=TODO_ -e NMOS_PORT=TODO_ -e NMOS_SEED=TODO_ \
  -e NMOS_REGISTRY_ADDRESS=registry.example.com \
  -p TODO_:TODO_ \
  ghcr.io/reckja/mxl-audio-cross:TODO_
```

The image is built by `docker/Dockerfile`. libmxl comes from `scripts/build-mxl.sh` at a pinned commit. Examples for Kubernetes, Compose and Prometheus are in `deploy/`.

Try only the WebUI demo (no backend):

```sh
python3 -m http.server 8080
# open http://localhost:8080/web/index.html
```

Serve the repository root: the manual (`web/manual.html`) reads `docs/manual.md`.

## Settings

All settings are environment variables.

| Variable | Default | Meaning |
| --- | --- | --- |
| `WEB_PORT` | none, required (default `TODO_`) | Port of the WebUI, the API, the health checks and the metrics |
| `NMOS_PORT` | `TODO_` | Port of the NMOS node API (IS-04, IS-05) |
| `NMOS_SEED` | `TODO_` | Seed for the stable NMOS IDs (UUIDv5). Keep it, or all IDs change |
| `NMOS_LABEL` | `MXL Audio Cross` | Label of the NMOS node |
| `NMOS_TAGS` | empty | Tags on the node (format `TODO_`) |
| `NMOS_REGISTRY_ADDRESS` | empty | Address of the IS-04 registration API. Empty: find it by DNS-SD |
| `NMOS_REGISTRY_PORT` | `TODO_` | Port of the registration API |
| `NMOS_QUERY_ADDRESS` | empty | Address of the IS-04 query API |
| `NMOS_QUERY_PORT` | `TODO_` | Port of the query API |
| `NMOS_DNS_SD` | `TODO_` | Switch for DNS-SD discovery of registry and query API |
| `NMOS_HOST_ADDRESS` | empty | Address that the node announces. Needed when the container has more than one |
| `NMOS_MXL_DOMAIN_ID` | empty | Value the senders report as `mxl_domain_id` (name `TODO_`, confirm with the owner) |
| `MXL_ENABLED` | `false` | `true`: use the real libmxl and run the audio thread. `false`: a mock, nothing is moved (the container starts without libmxl) |
| `MXL_LIB_PATH` | `libmxl.so` | File name or path of libmxl. A bare name is searched in `LD_LIBRARY_PATH` |
| `MXL_DOMAIN_SCAN_PATH` | `/Volumes/mxl` | Directory with the MXL domains of the platform. Inputs are read from a domain below it, never written (see "MXL" below) |
| `MXL_OUTPUT_DOMAIN_DIR` | none, required when `MXL_ENABLED=true` (`TODO_` default) | Directory of the own MXL domain. The output flows are written here. Must be on a RAM file system (tmpfs) |
| `MXL_OUTPUT_DOMAIN_ID` | UUIDv5 from `NMOS_SEED` | Id of the own domain (`domain_def.json`) |
| `MXL_HISTORY_DURATION_NS` | `200000000` | Ring buffer depth of the own domain (written to its `options.json`) |
| `MXL_CLEANUP_ON_EXIT` | `false` | Remove the own domain (and so its flows) on a clean stop. Never removes a domain with another id |
| `MXL_COMMIT_SAMPLES` | `240` (5 ms) | Block size of the audio thread and `maxCommitBatchSizeHint` of the output flows. 16 up to a quarter of the history |
| `MXL_LATENCY_SAMPLES` | one block (`TODO_` not in the platform contract) | How long after its end a block is read. Raised to the commit size of the slowest connected input plus 1 ms |
| `PLAYER_RT_PRIORITY` | off | `SCHED_FIFO` priority of the audio thread, 1 to 49. If the kernel refuses, a warning and normal scheduling |
| `SHUTDOWN_TIMEOUT_S` | `TODO_` | Seconds to wait for a clean stop |
| `STATE_DIR` | `/config` | Where the state is stored. Mount a volume |
| `API_TOKEN` | empty | Bearer token for changing calls. Empty: changes are open |
| `LOG_LEVEL` | `info` | `error`, `warn`, `info`, `debug` or `trace` |

## Ports

| Port | What |
| --- | --- |
| `WEB_PORT` (`TODO_`) | WebUI, `/api/v1`, `/livez`, `/readyz`, `/metrics` |
| `NMOS_PORT` (`TODO_`) | NMOS IS-04 and IS-05 |

## API overview

Details in `docs/api.md`.

| Call | What |
| --- | --- |
| `GET /api/v1/state` | Whole state |
| `PUT /api/v1/state` | Replace the state |
| `GET /api/v1/scenes` | List scenes |
| `POST /api/v1/scenes/{key}/recall` | Recall a scene (for Sofie and scripts) |
| `WS /api/v1/ws` | State events |
| `GET /livez`, `/readyz`, `/metrics` | Health and metrics |

Changing calls need `Authorization: Bearer <API_TOKEN>` when the token is set. `X-Source: <name>` names the caller.

## Metrics

Prometheus text on `/metrics`. Prefix `mxl_audio_cross_`. Names as in `src/api.rs` at the time of writing (`TODO_` re-check; xrun and late are not there yet).

| Metric | Meaning |
| --- | --- |
| `mxl_audio_cross_ready` | Engine state: 1 ready |
| `mxl_audio_cross_inputs`, `_outputs` | Number of inputs and outputs |
| `mxl_audio_cross_input_channels`, `_output_channels` | Channels read and written |
| `mxl_audio_cross_routed_channels` | Output channels that have a source |
| `mxl_audio_cross_applies_total` | How often a routing was applied |
| xrun, late | `TODO_` blocks that were late or lost |
| `mxl_audio_cross_nmos_registered` | NMOS registration state |
| `mxl_audio_cross_errors_total{cause}` | Errors by cause |

## MXL

- Switch on with `MXL_ENABLED=true`. A bad value of any MXL setting ends the process with exit code 78.
- **Inputs.** An IS-05 connection of a receiver gives `mxl_domain_id` and `mxl_flow_id`. The function looks for the domain below `MXL_DOMAIN_SCAN_PATH`: first a directory whose `domain_def.json` has this `id`, then a directory with that name. `TODO_` confirm this mapping with the platform. A connection that cannot be opened is logged and the input stays silent. A disconnect also gives silence. If the flow has fewer channels than the input, the rest is silence (a warning, once); if it has more, the extra channels are ignored.
- **Outputs.** Every output is one MXL audio flow (float32, 48 kHz, one ring buffer per channel) in the own domain. Its flow id is the one NMOS reports for the sender's flow, so `mxl_flow_id` of the sender is the real flow. The function never writes into another domain: it refuses to start if `MXL_OUTPUT_DOMAIN_DIR` is a domain with another id, or a non-empty directory without `domain_def.json`.
- **Channel count change.** The flow is replaced under the same id: the old flow ends and a new one with the new channel count starts. A receiver that was connected keeps reading the old flow until it connects again (`TODO_` confirm what connected receivers do, found out in M7).
- **Timing.** The audio thread works in blocks of `MXL_COMMIT_SAMPLES`. Block `E` is read from all inputs and written to all outputs with the same sample indexes, a little after its end time. So input and output samples are aligned by index and the cross adds a fixed delay of about one to two blocks (measured 6 ms with 5 ms blocks, see `CHANGELOG.md`). The host clock must be TAI (`CLOCK_TAI - CLOCK_REALTIME` = 37 s); if not, an error is logged and `tai_ok` is false.
- **Build libmxl** at the pinned commit: `scripts/build-mxl.sh /opt/mxl`. **Tests with the real library:** `LD_LIBRARY_PATH=/opt/mxl/lib cargo test --test mxl_integration -- --ignored --test-threads=1`.
- Building the crate needs libclang (bindgen) and access to GitHub (the official MXL Rust bindings are git dependencies at the pinned commit).

## Limits

- Copy only: no mixing, no gain, no delay, no sample-rate conversion.
- One source per output channel. An input channel may feed many output channels.
- 1 to 64 channels per input or output. Names have at most 24 characters.
- Audio format: float32, 48 kHz. Inputs with another sample rate are refused.
- A changed channel count replaces the MXL flow (same id). Receivers have to connect again (see `SPECIFICATION.md`).
- Listening over WebRTC is not part of the backend core yet.

## Contents

| Path | What |
| --- | --- |
| `SPECIFICATION.md` | What the function must do (normative) |
| `IMPLEMENTATION_PLAN.md` | Milestones, deviations, platform contract status |
| `src/` | Backend: model, routing engine, audio thread (`audio.rs`), MXL binding (`mxl_real.rs`, `mxl_raw.rs`), meters, API, NMOS |
| `tests/mxl_integration.rs` | Tests with the real libmxl (`--ignored`) |
| `web/index.html` | The WebUI |
| `web/manual.html` | Renders the manual in its own window |
| `docs/manual.md`, `docs/manual.de.md` | Manual, English and German |
| `docs/api.md` | HTTP API |
| `docs/UI-WISHES.md` | Collected wishes for the WebUI |
| `docs/DESIGN.md` | Design rules and deviations |
| `docker/`, `deploy/`, `scripts/` | Image, examples, libmxl build |
| `AGENTS.md` | Rules for the coding agent |
| `THIRD_PARTY_NOTICES.md` | Third-party notices |

## Licence

MIT, see `LICENSE`. Third-party notices: `THIRD_PARTY_NOTICES.md`. No GPL code.

## Latency

The header of the UI shows the current delay as a range (one to two blocks); the metric `mxl_audio_cross_block_samples` gives the block size.

The matrix adds about **6 ms** of audio delay on average (measured with real libmxl: 240-sample blocks, source committing in real time, normal scheduling, 2 cores, no load).

| Measure | Min | Mean | Max |
| --- | --- | --- | --- |
| Added by the cross (input head to output head) | 240 samples (5.0 ms) | 288 samples (6.0 ms) | 480 samples (10.0 ms) |

- The delay comes from the block size (`MXL_COMMIT_SAMPLES`, default 240 samples = 5 ms) plus the lag `MXL_LATENCY_SAMPLES` that keeps reads behind the writer. A smaller block size lowers it and costs CPU.
- Not part of the number: the delay of the sender before the cross and of the receiver after it.
- Not measured yet: under load, with `SCHED_FIFO` on the platform, on real hardware. Treat 6 ms as the figure of a quiet test system until the platform test confirms it.
- Fixed per setting: the delay is the same for every routed channel, so channels stay in phase with each other.
