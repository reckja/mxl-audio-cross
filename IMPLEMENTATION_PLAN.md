# Implementation plan

State of 2026-12-31. Status words: **Done**, **In progress**, **TODO_** (not started or not decided).

## Milestones

| # | Milestone | Acceptance criteria | Status |
| --- | --- | --- | --- |
| M0 | WebUI demo (v0.1.0) | One HTML file, matrix, scenes, manual EN and DE, runs on demo data | Done |
| M1 | State model and routing engine | JSON shape equals the WebUI state; validation; scene recall; `process` copies, silences, never mixes and does not allocate; unit tests pass | Done |
| M2 | HTTP API and health | All calls of `docs/api.md` work; token and `X-Source`; WebSocket events; `/livez`, `/readyz`, `/metrics`; tests with `tower::ServiceExt` | In progress |
| M3 | Config, persistence, shutdown | All env vars of the README read; atomic state file in `STATE_DIR`; clean stop within `SHUTDOWN_TIMEOUT_S`; `--version` | In progress |
| M4 | NMOS IS-04 and IS-05 | Node registers at a registry; every input is a receiver, every output a sender; IDs from seed and key are stable; label and delete follow; channel count change keeps the IDs (D1); IS-05 connect and disconnect work; tests against a mock registry | In progress |
| M5 | MXL binding (FFI) | Read input flows, write output flows with libmxl at the pinned commit; missing flow gives silence; flow replaced on channel count change; integration tests (`--ignored`) pass in CI | TODO_ |
| M6 | Container and CI | Image builds, runs as user 1000, `--version` smoke test; CI green; release workflow checks tag, changelog and never overwrites | Done (files written; not run yet) |
| M7 | Test with real MXL and a real registry | Done by the colleague Adi once a first version exists. Result and open points are written down here | TODO_ |
| M8 | Listening (WebRTC, WHEP) | One stream per listened channel | TODO_ (later) |

## Deviations

| # | Deviation | Reason | Decision |
| --- | --- | --- | --- |
| D1 | A channel count change keeps the sender or receiver ID. Platform contract V3 proposed a new key, a new flow and a new sender. | Connections should stay as far as possible; the UI edits the channel count in place | Owner, 2026-12-31 |

Consequence of D1: the MXL flow still has to be replaced, because its channel count is fixed. Open: does the flow ID change, and what a connected NMOS receiver does (`TODO_`, found out in M7).

## Platform contract V1 to V14

The text of the contract (project doc `claude/SPECIFICATION.md`) was **not available** to the agent that wrote this file. Only V2 and V3 are known from `docs/api.md`. Every other title is `TODO_` and must be copied from the contract by the owner. Do not read the status of those rows as checked.

| # | Requirement | Status | Note |
| --- | --- | --- | --- |
| V1 | Configuration from env; bad value exits 78; one table in README; state under `STATE_DIR` | Partly | `src/config.rs`, `src/nmos/config.rs`; JSON config file and `LIBRARY_DIR` `TODO_` |
| V2 | MXL domains and flows (`MXL_DOMAIN_SCAN_PATH`, own output domain, history, TAI check) | Gap | Behind the `MxlIo` trait with a mock; FFI `TODO_`, tested by the MXL colleague |
| V3 | NMOS IDs are UUIDv5 from `NMOS_SEED` and the stable key; label change pushed at once | Done, deviation D1 | `src/nmos/ids.rs`; channel-count change keeps IDs (owner decision 2026-12-31) |
| V4 | Registry from env, no DNS-SD | Done | `src/nmos/config.rs`; `NMOS_DNS_SD=true` only warns |
| V5 | Only IP literals are announced | Done | `src/nmos/resources.rs` test |
| V6 | All ports from env; exit 75 if a port cannot be bound | Partly | `WEB_PORT` required; `NMOS_WS` on `NMOS_PORT`+1 `TODO_` |
| V7 | `/livez`, `/readyz`, `/metrics` | Partly | `src/api.rs`; xrun/late metrics need the audio thread |
| V8 | Clean shutdown, exit 143, node deregistered | Partly | `src/main.rs`; MXL writers and domain cleanup `TODO_` |
| V9 | IS-05 with `mxl_domain_id`, `mxl_flow_id`, `master_enable`; routing display from the Query API | Partly | `src/nmos/api.rs`; names of the parameters to confirm |
| V10 | Config export and import | Gap | `GET/PUT /api/v1/state` exists; the export format of the contract is `TODO_` |
| V11 | State and library separated | Partly | `state.json` written atomically; library not applicable yet (no files) |
| V12 | Real time, no root, resources | Gap | Container runs as 1000; RT thread not built yet |
| V13 | Widgets | Gap (later) | Not in the first version |
| V14 | Acceptance table | In progress | This table |

Done so far under the contract (as far as it is known): real-time rules in the engine (no allocation, no lock, atomic swap), pinned libmxl commit, image label `io.dmf.mxl.revision`, non-root image, health endpoints specified. NMOS: in progress. API: in progress. MXL FFI: `TODO_`. Real-MXL test: the colleague Adi, later.
