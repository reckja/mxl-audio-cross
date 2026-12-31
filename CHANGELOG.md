# Changelog

## Unreleased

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
