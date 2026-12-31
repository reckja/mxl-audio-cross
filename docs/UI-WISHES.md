# WebUI wishes

Collected before building (2026-12-31). `Done` means it is in the first draft on demo data. The real behaviour needs the backend.

## From the owner

| # | Wish | State |
| --- | --- | --- |
| 1 | Grid in the style of [nmos_crosspoint](https://github.com/3dmedium/nmos_crosspoint), audio only | Done |
| 2 | Create inputs and outputs dynamically, with channels and assignment | Done |
| 3 | Common channel formats as templates | Done (Mono, Stereo, LCR, 5.1, 5.1.4, 7.1, 7.1.4, 8 ch, 16 ch, Custom) |
| 4 | Listen over WebRTC at input and output, per channel | Draft: test tone, WHEP missing |
| 5 | Something lighter than a level meter | Done: signal lamps (simulated) |
| 6 | Dark mode; light; automatic | Done |
| 7 | Remark field on inputs and outputs | Done |
| 8 | Tags on groups of channels, with a remark; **tags can span flows** (answered 2026-12-31) | Done: global tags |
| 9 | Manual as Markdown in its own window | Done |
| 10 | Design after [audio/ui](https://www.audio-ui.dev) | Done (tokens of aPlay) |

## Proposed and accepted

| # | Wish | State |
| --- | --- | --- |
| 11 | Pick input flows from the registry (label, channel count, status) | Draft: mock list |
| 12 | Show a missing input and what the output does (silence) | Done |
| 13 | Presets (scenes) | Done, in the browser |
| 14 | Optional short fade when a crosspoint changes | Setting only |
| 15 | Show the routing state from IS-05 and IS-08 | Open |
| 16 | Fold inputs and outputs like in NMOS Crosspoint, fold all | Done |
| 17 | Copy an output as a new output (for a different channel count) | Done |
| 18 | Scenes recalled by API, so that Sofie can set them | Draft: scene keys, active-scene chip, demo recall; API in `docs/api.md` |

## Open questions

- Scene recall by API: default port, one token or a separate one, wait for the audio or return at once (see `docs/api.md`).
- Which Sofie version, and does Sofie need a reply it can read back?
- Should a scene recall in the UI ask for confirmation?
