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
| `MXL_DOMAIN_SCAN_PATH` | `TODO_` | Directory of the MXL domain |
| `MXL_CLEANUP_ON_EXIT` | `TODO_` | Remove the flows this function made when it ends |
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

## Limits

- Copy only: no mixing, no gain, no delay, no sample-rate conversion.
- One source per output channel. An input channel may feed many output channels.
- 1 to 64 channels per input or output. Names have at most 24 characters.
- Audio format: float32, 48 kHz (`TODO_` confirm against the MXL flow definition).
- A changed channel count briefly interrupts that flow (see `SPECIFICATION.md`).
- Listening over WebRTC is not part of the backend core yet.

## Contents

| Path | What |
| --- | --- |
| `SPECIFICATION.md` | What the function must do (normative) |
| `IMPLEMENTATION_PLAN.md` | Milestones, deviations, platform contract status |
| `src/` | Backend: model, routing engine (more in progress) |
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
