# mxl-audio-cross

MXL Audio Matrix: a crosspoint for audio on MXL. It reads MXL audio flows and writes new ones, built from chosen channels of the inputs. It never mixes. Each new flow is announced as an NMOS sender.

**Status:** first WebUI draft on demo data. There is no backend, no audio engine and no NMOS yet.

## Why

A console such as the Fairlight takes one 16-channel AES67 stream, but the signals come from many places. The cross builds that 16-channel stream from channels of several MXL flows. Other formats reach MXL through the gateways (ST 2110, ALSA).

## Try the WebUI

The UI is one HTML file without dependencies or build step.

```sh
python3 -m http.server 8080
# open http://localhost:8080/web/index.html
```

Serve the repository root, not only `web/`: the manual (`web/manual.html`) reads `docs/manual.md`.

## Contents

| Path | What |
| --- | --- |
| `web/index.html` | The WebUI draft (matrix, folding, inputs, outputs, global tags, scenes, theme, language) |
| `web/manual.html` | Renders the manual in its own window |
| `docs/manual.md`, `docs/manual.de.md` | Manual, English and German |
| `docs/UI-WISHES.md` | Collected wishes for the WebUI |
| `docs/api.md` | Draft of the HTTP API (scene recall for Sofie) |
| `AGENTS.md` | Rules for the coding agent |
| `docs/DESIGN.md` | Design rules and deviations |
| `THIRD_PARTY_NOTICES.md` | Third-party notices |

## Design

The UI follows the Modern direction of [audio/ui](https://www.audio-ui.dev), with the same tokens as aPlay (`docs/DESIGN.md`). Light, dark and automatic theme, English and German.

## Licence

MIT, see `LICENSE`.
