# Changelog

## Unreleased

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
