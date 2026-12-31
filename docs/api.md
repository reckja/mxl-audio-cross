# MXL Audio Cross API (draft)

**Status: proposal, nothing is built.** Names, paths and the port are not decided; everything marked `TODO_` needs the owner's answer. The conventions follow the aPlay API (`docs/api.md` in the aPlay repository) so that bridges and control systems can treat both alike.

Everything the web UI can do should run through this API. The UI is a client like any other. The first reason for the API is **scenes**: a control system such as [Sofie](https://github.com/Sofie-Automation/sofie-core) recalls a stored routing with one HTTP call.

- Base: `http://<host>:<WEB_PORT>/api/v1` (`WEB_PORT`: `TODO_` default)
- Format: JSON. Errors come as `{"error":"…"}`. Success of a command: `{"ok":true}`
- Status codes: `400` invalid input, `401` token missing or wrong, `404` unknown key, `409` wrong state, `503` audio engine not reachable

## Access and token

Reading (GET) is open. If `API_TOKEN` is set, every change (POST, PUT, DELETE) needs `Authorization: Bearer <token>`. Every change may carry `X-Source: <name>` (letters, digits, `-`, `_`, at most 16 characters, for example `sofie`). The log records it as the source of the change and the UI shows it (*by API*).

## Scenes

A scene holds the complete routing of all outputs. It has a **key** (stable, made when first saved, never reused) and a **name** (for people, can be renamed).

| Call | What it does |
| --- | --- |
| `GET /scenes` | List: `[{"key":"hall-mics","name":"Hall Mics"}]` |
| `GET /scenes/{key}` | One scene with its routes |
| `PUT /scenes/{key}` | Store the **current** routing under this key. Body `{"name":"Hall Mics"}`. Creates or replaces |
| `POST /scenes/{key}/recall` | Set the routing of the scene. `404` for an unknown key |
| `DELETE /scenes/{key}` | Delete the scene |
| `GET /scenes/active` | The active scene: `{"key":"hall-mics","by":"api","changed":false}` or `null` |

**Recall is exact.** Output channels that the scene does not contain become unrouted. An input that no longer exists leaves its channels unrouted. The call returns when the routing is set; the audio follows within one commit.

```
curl -X POST -H "Authorization: Bearer $TOKEN" -H "X-Source: sofie" \
  http://<host>:<port>/api/v1/scenes/hall-mics/recall
```

## Routing

| Call | What it does |
| --- | --- |
| `GET /state` | The whole state: inputs, outputs, routes, tags, active scene |
| `PUT /outputs/{key}/routes` | Set crosspoints of one output. Body `[{"channel":0,"source":{"input":"studio-a","channel":3}}]`; `"source":null` clears a channel |

An output channel has at most one source. An input channel may feed any number of output channels.

## Feedback

`GET /ws` (WebSocket) sends a message when routing, scenes, tags or the status of an input change. The web UI follows an API recall through it, so that a scene set from Sofie shows up in every open browser.

## Levels and NMOS source (proposal)

- **Levels:** the same WebSocket sends one peak value per channel, about 10 per second, as one small binary frame (one byte per channel, 0 to 255 for -60 dBFS to 0 dBFS, plus a clip flag). The function takes the peak of each block of the input channels it already reads, so no extra copy is needed. Output meters need no data of their own: an output channel shows the level of the input channel that is routed to it. `TODO_` frame layout and rate.
- **Source of an input:** `GET /inputs/{key}` includes `nmos: { sink, sender, state }` when the flow comes from an NMOS receiver. `state` is `active`, `none` or `disabled`. The function reads it from the node of that receiver: IS-05 `GET .../single/receivers/{id}/active` gives `sender_id` and `master_enable`, and IS-04 gives the `subscription` of the receiver and the label of the sender. Changes arrive through the IS-04 Query API WebSocket subscription or by polling. `TODO_` which of the two.
- **Registration (proposal):** creating an input without a source flow registers an IS-04 **receiver** for it on the node of this function. Label = name of the input, id = UUIDv5 from the stable key (platform contract V2), formats from the channel count. Renaming updates the label, deleting removes the receiver. The function follows the IS-05 connection of that receiver and reads the flow of the connected sender. `TODO_` how a sender's MXL flow reaches this receiver (transport parameters of an MXL sender) and which API creates the input first.

## Sofie

Sofie's timeline state resolver has a device that sends HTTP requests; a POST to the recall address above is enough. This needs checking against the Sofie version in use (`TODO_`). Two ways to call it:

- **A timeline object** per scene: the rundown sets the scene when the piece plays.
- **An action** that the operator triggers.

Open: which Sofie version, and whether a scene call needs a reply that Sofie can read back (for example the active scene via `GET /scenes/active`).

## Open questions

- Default port, and whether the API and the UI share one port as in aPlay (`TODO_`).
- Should `recall` wait for the audio to follow, or return at once?
- Authentication: one token for everything, as in aPlay, or a separate token for scene recall?

## Channel count change (proposal)

A change of the channel count updates the IS-04 receiver (input) or sender, flow and source (output) at once. The MXL channel count is fixed per flow, so the backend needs a new flow behind the scenes (platform contract V3). `TODO_`: how the old flow is retired, and whether a sender keeps its ID.
