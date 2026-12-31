# Changelog

## Unreleased

## [0.2.0-rc.2] - 2026-12-31

Second release candidate. Changes since rc.1:

- Inputs: the format follows from the channel count (1 Mono, 2 Stereo, 4 Quad, 6 5.1, 8 7.1, otherwise "N ch"); the format picker of the input dialog is gone. New input field `name_auto`: while set (empty name in the dialog) the name follows the label of the connected NMOS sender; a name set by a user stays. Old states load with `name_auto: false`. The 5.1.4, 7.1.4, 8 ch and 16 ch presets remain for outputs only.

## [0.2.0-rc.1] - 2026-12-31

First release candidate for the test on the real platform. Backend (API, NMOS IS-04/IS-05, real libmxl engine), WebUI with meters and delay display, image with libmxl. Not yet tested on the real platform or with a real NMOS registry; open points are marked `TODO_`.

MXL engine (branch `feat/mxl-engine`). Tested with the real libmxl at the pinned commit in a sandbox (not on the real platform, not with a real NMOS registry).

- The header shows the current delay of the matrix (one to two blocks, for example "Delay 5–10 ms"). The value comes from the block size of the running engine (`delay_ms` in the meters WebSocket, new metric `mxl_audio_cross_block_samples`). The demo shows the default.
- `MXL_ENABLED=true` runs the real libmxl: one audio thread (`std::thread`, no allocation, lock, log or file access in the loop) reads all connected input flows and writes all output flows with the same sample indexes. It only copies; unrouted channels and missing inputs are silence. A routing change takes effect at a block boundary.
- One MXL audio flow per output (float32, 48 kHz, `maxCommitBatchSizeHint` = block size), flow id equal to the NMOS flow id. A channel count change replaces the flow under the same id (D1); removing an output ends its flow.
- IS-05 connections open the input flow (the domain is found under `MXL_DOMAIN_SCAN_PATH` by the id in `domain_def.json`); a disconnect gives silence.
- New settings: `MXL_ENABLED`, `MXL_LIB_PATH`, `MXL_OUTPUT_DOMAIN_DIR`, `MXL_OUTPUT_DOMAIN_ID`, `MXL_HISTORY_DURATION_NS`, `MXL_CLEANUP_ON_EXIT` (now implemented), `MXL_COMMIT_SAMPLES`, `MXL_LATENCY_SAMPLES`, `PLAYER_RT_PRIORITY`. The function never writes into a foreign domain.
- Level meters (`meters.rs`, peak per channel, atomics), engine counters (`EngineStats`: late blocks, blocks, real-time state, TAI check, input misses, write errors).
- Start check: `CLOCK_TAI - CLOCK_REALTIME` must be 37 s, else an error is logged (the function still starts).
- `scripts/build-mxl.sh` rewritten: libmxl dependencies by vcpkg (stduuid, spdlog, fmt, picojson), libuuid from the system through an overlay port (sourceforge.net is not needed); CI job `mxl-integration` switched on.
- Writers use `mxl-sys` directly (`src/mxl_raw.rs`): the `mxl` crate at the pinned commit passes a freed options string to libmxl. `TODO_` report upstream.

Backend core (branch `feat/backend-core`). Not yet tested against a real MXL domain or NMOS registry.

- Rust crate with the state model (JSON shape of the WebUI, validation, scene recall) and the routing engine (copy only, never mix, unrouted is silence, atomic swap of the route table).
- HTTP API: `GET/PUT /api/v1/state`, `GET /api/v1/scenes`, `POST /api/v1/scenes/{key}/recall`, `WS /api/v1/ws`, `/livez`, `/readyz`, `/metrics`.
- NMOS IS-04 and IS-05: every input a receiver, every output a sender.
- Channel count change keeps the sender and receiver ID (deviation D1).
- Settings by environment variables (see README).
- Dockerfile (non-root, user 1000), `scripts/build-mxl.sh` (libmxl at a pinned commit), CI, container and release workflows, Dependabot.
- Deployment examples for Kubernetes, Compose and Prometheus (`deploy/`).
- `SPECIFICATION.md`, `IMPLEMENTATION_PLAN.md`; README and `docs/api.md` rewritten.

## [0.1.0] - 2026-12-31

First release: **demo UI only**. There is no backend yet: meters, CPU load, listening and the NMOS registry push are simulated.

- First WebUI draft on demo data: crosspoint matrix, dynamic inputs and outputs with format templates, channel names, remarks, tags with remarks, scenes, signal lamps (simulated), listening (test tone), settings, theme (auto, light, dark), language (EN, DE).
- Manual in English and German, rendered from Markdown in its own window.
- Tags are global and can hold channels of any input or output (tag manager, chips on rows and group headers).
- Inputs and outputs fold like in NMOS Crosspoint; Fold all and Unfold all.
- Copy an output as a new output (other channel count, routes optional).
- Scenes have a stable key. The header shows the active scene and whether the UI or the API recalled it. Scene API draft in `docs/api.md`, demo recall with `mxlCross.recall(key)`.
- `AGENTS.md` derived from aPlay.
- Every input is an NMOS receiver, every output an NMOS sender; channel count editable afterwards and pushed to the registry (demo chip and log).
- CPU load chip (demo: simulated); multi-select tag filter; used/total chips removed.
- CI job `mxl-integration` is switched off until the MXL FFI exists (`build-mxl.sh` failed on a missing stduuid dependency; `TODO_`).
- `GET /api/v1/nmos` (registered, registry, connections); every 5 s the connected sender of each receiver is read from the registry Query API and shown in the input header.
- WebUI: folded inputs show the name vertically in the header (with status lamp); the empty header row shrinks when all inputs are folded.
- Engine metrics on `/metrics` (blocks, late blocks, resyncs, input misses, write errors, realtime, tai_ok); level meters over `WS /api/v1/meters` (about 20 per second); the WebUI shows the real levels in backend mode.
- Dockerfile builds libmxl inside the image on Ubuntu 24.04 (same base as the runtime, so the C++ libraries match).
- Latency documented: about 6 ms added by the matrix (README, manual, specification).
