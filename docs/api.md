# MXL Audio Cross API

**Status:** the endpoint set below is the target of the backend core (branch `feat/backend-core`). The implementation is in progress; parts marked `TODO_` are not confirmed. The conventions follow the aPlay API so that bridges and control systems can treat both alike.

Everything the web UI can do runs through this API. The UI is a client like any other. The first reason for the API is **scenes**: a control system such as [Sofie](https://github.com/Sofie-Automation/sofie-core) recalls a stored routing with one HTTP call.

- Base: `http://<host>:<WEB_PORT>/api/v1` (`WEB_PORT`: `TODO_` default)
- Format: JSON. Errors come as `{"error":"..."}`. Success of a command: `{"ok":true}`
- Status codes: `400` invalid input, `401` token missing or wrong, `404` unknown key, `409` wrong state, `503` not ready

## Access and token

Reading (GET) is open. If `API_TOKEN` is set, every change (POST, PUT, DELETE) needs `Authorization: Bearer <token>`. Every change may carry `X-Source: <name>` (letters, digits, `-`, `_`, at most 16 characters, for example `sofie`). The state records it as the source of the change and the UI shows it (*by API*).

## Endpoints

| Call | What it does |
| --- | --- |
| `GET /api/v1/state` | The whole state: inputs, outputs, routes, tags, scenes, active scene |
| `PUT /api/v1/state` | Replace the whole state. The body is validated first (duplicate keys, names of 1 to 24 characters, 1 to 64 channels, routes to existing channels); invalid gives `400` and nothing changes. The routing is applied as one atomic change |
| `GET /api/v1/scenes` | List: `[{"key":"hall-mics","name":"Hall Mics"}]` |
| `POST /api/v1/scenes/{key}/recall` | Set the routing of the scene. `404` for an unknown key |
| `GET /api/v1/nmos` | NMOS status: registry, registered yes or no, node, senders and receivers. Body layout `TODO_` |
| `WS /api/v1/ws` | State events (see below) |
| `WS /api/v1/meters` | Levels every 50 ms: `{"in":{key:[0..1]},"out":{...},"delay_ms":{"min":5,"max":10}}`. `delay_ms` (delay of the matrix, one to two blocks) is only present while the engine runs. |
| `GET /livez` | `200` while the process runs |
| `GET /readyz` | `200` when the state is loaded, the routing is applied and the MXL binding is up; else `503` |
| `GET /metrics` | Prometheus text, prefix `mxl_audio_cross_` |

Saving, renaming and deleting scenes, and editing inputs, outputs and tags, are done with `PUT /api/v1/state` (the scenes and the tags are part of the state). Separate calls for them: `TODO_`.

## State

`GET /api/v1/state` returns the JSON that the WebUI keeps in `localStorage`. Sketch (keys as in `src/model.rs`):

```json
{
  "inputs":  [{"key":"studio-a","name":"Studio A","name_auto":false,"note":"","status":"online","collapsed":false,
               "nmos":{"sink":"","sender":"","state":"","own":false},
               "channels":[{"label":"L"},{"label":"R"}]}],
  "outputs": [{"key":"console","name":"Console","note":"","status":"online","collapsed":false,
               "channels":[{"label":"1","src":{"in":"studio-a","ch":1}},{"label":"2"}]}],
  "tags":    [{"id":"t1","name":"Hall","note":"","members":[{"k":"in","key":"studio-a","ch":0}]}],
  "scenes":  {"hall-mics":{"name":"Hall Mics","map":{"console/0":"studio-a/1"}}},
  "activeScene": {"key":"hall-mics","by":"api"}
}
```

An output channel has at most one source (`src`); no `src` is silence. An input channel may feed any number of output channels.

## Scene recall

**Recall is exact.** Output channels that the scene does not contain become unrouted. An input that no longer exists leaves its channels unrouted. The call returns when the routing is set; the audio follows within one block (`TODO_` whether the call should wait for it).

```
curl -X POST -H "Authorization: Bearer $TOKEN" -H "X-Source: sofie" \
  http://<host>:<port>/api/v1/scenes/hall-mics/recall
```

The active scene is part of the state: `"activeScene":{"key":"hall-mics","by":"api"}`. `by` is `ui` or the `X-Source` value.

## WebSocket

`WS /api/v1/ws` sends a text message when routing, scenes, tags, inputs or outputs change, so that a scene set from Sofie shows up in every open browser. Message layout: `TODO_` (proposal: `{"event":"state","state":{...}}`). Level data (peak lamps) is not part of this version (`TODO_`).

## Channel count change

A change of the channel count (by `PUT /api/v1/state`) **keeps the ID** of the sender or receiver (deviation D1 in `IMPLEMENTATION_PLAN.md`). The MXL channel count is fixed per flow, so the backend replaces the MXL flow behind the same sender and updates IS-04 (sender, flow, source, or receiver) at once. Routes of kept channels stay; routes and tags of removed channels are cleared. `TODO_`: whether the flow ID changes, and what a receiver connected by IS-05 does.

## NMOS source of an input

`nmos` in an input holds `sink`, `sender`, `state` (`active`, `none` or `disabled`) and `own`. The function reads it from the node of the receiver: IS-05 `GET .../single/receivers/{id}/active` gives `sender_id` and `master_enable`; IS-04 gives the `subscription` of the receiver and the label of the sender. `TODO_` Query API WebSocket subscription or polling.

## Sofie

Sofie's timeline state resolver has a device that sends HTTP requests; a POST to the recall address is enough. Check it against the Sofie version in use (`TODO_`).

## Open questions

- Default ports, and whether the API and the UI share one port (`TODO_`).
- Should `recall` wait for the audio to follow, or return at once?
- One token for everything, or a separate token for scene recall?
