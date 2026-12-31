# Specification

Normative. The words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119. Values marked `TODO_` are not decided; do not invent them. The platform contract (V1 to V14) is adopted for this repository; its status is in `IMPLEMENTATION_PLAN.md`.

## 1. Purpose

The function is an audio crosspoint on MXL. It reads MXL audio flows (inputs) and writes new MXL audio flows (outputs). Each output channel is a copy of one input channel or silence.

## 2. Routing

1. The function MUST copy samples. It MUST NOT mix, add, scale, delay or resample.
2. Every output channel MUST have at most one source.
3. An input channel MAY feed any number of output channels.
4. An output channel without a source MUST carry silence (all samples 0.0).
5. If the flow of an input is missing, the output channels routed to it MUST carry silence. The output flow MUST keep running.
6. A routing change MUST take effect at a block boundary. A block MUST never contain samples of the old and the new routing in the same channel.
7. The audio path MUST NOT allocate, lock, log or touch files or the network. A new routing is compiled by the control side and swapped in with one atomic pointer store.

## 3. Inputs and outputs

1. An input is an NMOS receiver. An output is an NMOS sender with its own MXL flow.
2. Every input and output has a stable key. The key is made once and never reused.
3. The NMOS IDs of node, device, source, flow, sender and receiver MUST be UUIDv5 values derived from `NMOS_SEED` and the key (V2). The same seed and key MUST give the same IDs after a restart.
4. A name has 1 to 24 characters. A device has 1 to 64 channels.
5. The state MUST be validated on every write (duplicate keys, names, channel counts, routes to channels that do not exist). Invalid input MUST be rejected with `400`.

## 4. Channel count change

1. The sender or receiver ID MUST stay the same when the channel count changes (deviation D1, owner decision 2026-12-31).
2. The MXL channel count is fixed per flow (V3). The function MUST therefore replace the MXL flow behind the same sender. The flow ID MAY change; `TODO_` whether it does.
3. The IS-04 resources (sender, flow, source, or receiver) MUST be updated in the registry at once.
4. IS-05 connections to a changed sender MAY be dropped by the peer; the function MUST NOT claim otherwise. `TODO_` behaviour of connected receivers.
5. Routes and tags of removed channels MUST be cleared. Routes of kept channels MUST be kept.
6. During the replacement the output MUST send silence or nothing; it MUST NOT send a mix of old and new layout.

## 5. Scenes

1. A scene holds the complete routing of all outputs. It has a stable key and a name.
2. Recall MUST be exact: output channels that the scene does not hold become unrouted. Channels of inputs that no longer exist become unrouted.
3. A recall MUST be one atomic routing change.
4. The state keeps the active scene and who set it (`ui` or the `X-Source` of the API call).
5. Recall of an unknown key MUST give `404`.

## 6. API

Full list in `docs/api.md`.

1. The API is HTTP with JSON under `/api/v1`. Errors are `{"error":"..."}`.
2. Reads (GET) are open. If `API_TOKEN` is set, every changing call MUST carry `Authorization: Bearer <token>` and else gets `401`. The token MUST NOT be logged.
3. A changing call MAY carry `X-Source` (letters, digits, `-`, `_`, at most 16 characters). The function MUST record it as the source of the change.
4. `WS /api/v1/ws` MUST send an event when routing, scenes, tags, inputs or outputs change. A recall from the API MUST show up on every open WebSocket.
5. `/livez`, `/readyz` and `/metrics` are open (see 8).

## 7. NMOS

1. The function is one NMOS node with one device (`TODO_` confirm) and implements IS-04 (node API, registration) and IS-05 (connection) for its senders and receivers.
2. It MUST register at the registry given by `NMOS_REGISTRY_ADDRESS` and `NMOS_REGISTRY_PORT`, or find one by DNS-SD if `NMOS_DNS_SD` allows it.
3. It MUST keep the registration alive (heartbeat) and register again after the registry was lost.
4. A rename MUST update the label. A delete MUST remove the resource from the registry.
5. Formats: audio, float32 (MXL), 48 kHz, channel count of the device. `TODO_` exact IS-04 format and transport values of an MXL sender and receiver.
6. IS-08 channel mapping is not part of this version (`TODO_` owner decision).

## 8. Health, metrics, logging

1. `GET /livez` MUST return `200` while the process runs.
2. `GET /readyz` MUST return `200` only when the state is loaded, the routing is applied and the MXL binding is up. Otherwise `503`. Registration at the NMOS registry SHOULD NOT make the function not ready; it is a metric.
3. `GET /metrics` MUST give Prometheus text with the prefix `mxl_audio_cross_`: engine state, input and output channel counts, routed channels, apply count, xrun and late blocks, NMOS registered, errors by cause. Exact names: `TODO_`.
4. Logs go to stdout. `LOG_LEVEL` sets the level. Logs MUST NOT contain the token.

## 9. Persistence

1. The state is stored as JSON in `STATE_DIR`. A write MUST be atomic (write a temporary file, then rename).
2. The function MUST start with an empty state if there is none, and MUST refuse to start on a state that fails validation (and say why).

## 10. Shutdown

1. On SIGTERM or SIGINT the function MUST stop taking new changing calls, stop the audio, deregister from NMOS and end within `SHUTDOWN_TIMEOUT_S`.
2. If `MXL_CLEANUP_ON_EXIT` is on, it MUST remove the MXL flows it made. Else it MUST leave them.
3. The exit code MUST be 0 after a clean stop.

## 11. Process and container

1. The binary MUST answer `--version` with the version of `Cargo.toml` and exit 0 without touching MXL or the network.
2. The image MUST run as user 1000, not root, with a read-only root file system. Only `/config` is written.
3. The image MUST carry the label `io.dmf.mxl.revision` with the pinned libmxl commit.
4. A release image MUST never be overwritten.

## 12. Out of scope

Mixing, gain, delay, sample-rate conversion, recording, playback of files, WebRTC listening in the backend core (later), IS-08.
