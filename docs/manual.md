# Manual

Guide to the MXL Audio Cross: an audio crosspoint matrix for MXL. It builds new audio senders from the channels of existing flows. It never mixes. German: [manual.de.md](manual.de.md).

> **Status:** first UI draft. It runs on demo data and has no backend yet. Routing, listening and the signal lamps are simulated. The sections below say what the finished function will do and what the draft does today.

## Quick start

1. **+ From MXL** adds an input. Every input is one NMOS receiver with stable IDs. Give it a channel count and optionally a name and a remark. The format follows from the channel count: 1 is Mono, 2 is Stereo, 4 is Quad (L R Ls Rs), 6 is 5.1, 8 is 7.1, any other count is a block of *N* ch with the channel names 1…N. If you leave the name empty, it follows the connected sender (cut to 24 characters). A name you set yourself stays, also when another sender is connected. Emptying the name in the edit dialog makes it follow the sender again.
2. **+ To MXL** creates an output, a new sender: name, format (Mono, Stereo, LCR, 5.1, 5.1.4, 7.1, 7.1.4, 8 ch, 16 ch or Custom) and channel count.
3. Click a **crosspoint** (the circle where an input column on top meets an output row) to send that input channel to that output channel. Click again to clear it.
4. Use the **headphones** on a column or row header to listen to one channel.
5. Save the routing as a **scene** to recall it later.

## Concepts

- **Input («From MXL»).** Everything that comes out of MXL into the function: an MXL audio flow (float32, 48 kHz) that the function reads. Every input is an NMOS receiver of the function. You can change its channel count at any time (Edit); the change goes to the NMOS registry at once. Routes and tags of removed channels are cleared (the dialog tells you how many).
- **Output («To MXL»).** Everything the function sends back into MXL: a new MXL audio flow that the function writes and announces as an NMOS sender. Every output is an NMOS sender. You can change its channel count at any time; the change goes to the NMOS registry at once. Routes and tags of removed channels are cleared. A different count is a new output with a new flow and a new sender.
- **Crosspoint.** Connects one input channel to one output channel. **Every output channel has at most one source.** An input channel can feed any number of output channels. Output channels without a source carry silence.
- **No mixing.** Channels are copied, never added. That keeps the load small and the result bit-exact.
- **Missing input.** If an input flow is not delivered, the routed output channels carry silence and show a dashed lamp. The output keeps running.

## Header

| Control | What it does |
| --- | --- |
| **+ From MXL / + To MXL** | Add an input (from MXL) or an output (to MXL) |
| **Edit tags…** | Opens the tag manager: create, rename, delete tags, write remarks, pick channels |
| **Fold all / Unfold all** | Folds or unfolds every input and output |
| **Scenes** | Choose a scene, then **Recall** it. **Save…** stores the current routing, **Delete** removes the chosen scene (press twice). A chip names the active scene, whether the UI or the API recalled it, and whether the routing changed since |
| **API** | Shows the address that recalls the chosen scene over HTTP (for Sofie and other control systems) |
| Counter | Number of inputs, outputs and routed output channels |
| **Settings** | Switch fade and reset of the demo data |
| **Manual** | This manual in its own window |
| **Auto / Light / Dark** | Theme. Auto follows the system |
| **EN / DE** | Language |

## The matrix

- **Columns** (top) are the channels of the inputs, **From MXL**, grouped by input. Every group header shows the name, the status, the remark, how many of its channels are used (for example `6/8`) and the tags. A missing input is hatched.
- **Rows** (below) are the channels of the outputs, **To MXL**, grouped by output. The group row shows the name, the remark and the routed count (for example `9/16`). The arrow button in front of an output name folds the group (a click on the name does the same). A dot in a group row shows which input channels feed that output.
- **Folding**, as in NMOS Crosspoint. The arrow button in an input header (top) or in front of an output name (left) folds the group. A folded output hides its channel rows; dots show which input channels feed it. A folded input becomes one narrow column with its name written vertically; dots show which outputs it feeds. **Fold all** and **Unfold all** in the header do every group at once. The state is kept in this browser.
- **Drag with the mouse:** press on a crosspoint, hold, and move over others. If the first crosspoint was off, every crosspoint you pass is set; if it was on, every set crosspoint you pass is cleared. Moving down a column sends one input channel to many output channels. Along a row the last crosspoint wins, because an output channel has only one source. Touch and keyboard keep the plain toggle.
- Hovering a crosspoint highlights its row and column.
- **Keyboard:** Tab enters the matrix, the arrow keys move between crosspoints (folded inputs are skipped), Home and End jump to the first and last column, Space or Enter sets or clears the crosspoint.

## Inputs and outputs

- **Name length:** names of inputs, outputs, channels and tags are limited to **24 characters**. Longer names in a saved state are shortened when the page loads. A name that does not fit is cut with `…`; the full name is the tooltip.
- **Rename in place:** click a name (input, output or channel) and type. **Enter** or a click elsewhere saves, **Escape** cancels, an empty name is ignored. Folding is done with the arrow button only.
- The **pencil** opens the editor: name, remark and the name of every channel. The channel count cannot be changed.
- **Delete** (red, press twice) removes the input or output. Routes that used it are cleared.
- The **x** in an output header clears all routes of that output (press twice).
- **Copy as new output…** (in the output editor) makes a new output from an existing one: another name, another channel count, and the routes if you want them. Use it to change a channel count, because a different count is a new flow and a new sender.
- The status chip of an input shows **online** or **missing**. In the demo a click toggles it, so you can see how a missing input looks.

## Remarks and tags

- Every input and output has a **remark**. It appears under the name and as a tooltip.
- A **tag** marks a group of channels, for example *Commentary* or *Hall*. **Tags are global: one tag can hold channels of any input or output.** **Setting a tag on a channel:** click the tag area of a channel (right of the output name in a row, or the small tag symbol in an input column header). A list of all tags opens; tick the tags that channel should have. **Editing tags** (name, remark, delete, channel lists) is only possible in the tag manager, **Edit tags…** in the header or in that list.
- **Tag bar** (below the header): lists all tags with their channel count. Click a tag to **filter**: the matrix then shows only the channels of that tag, on each side (inputs, outputs) where the tag has channels. Folding is ignored while a filter is on. **All** or a second click on the tag ends the filter. The remark of the tag shows next to the bar.
- Tags show as chips on the channel rows of the outputs. On an input they are written upright next to the channel name in the column header (several tags are separated by commas); a click on them opens the tag list. The remark of a tag is its tooltip, and the tooltip also shows how many channels the tag holds in all.

## Listening

The **headphones** on a channel header listen to that single channel, on an input or on an output. Only one channel plays at a time. The bar at the bottom names it and stops it.

In this draft the sound is a **test tone**. The finished function will use one WebRTC (WHEP) stream per listened channel, like the monitor of aPlay.

## Level meters

Every channel has a small level meter (a thin bar, vertical in an input column header, horizontal in an output row). It shows the **peak** level: green is normal, amber is high, red means clipping (it stays for 1.2 s), an empty bar means no signal, and a dashed amber outline means the source is missing. An output meter shows the level of the input channel it is routed to. There is no scale, no peak hold and no RMS or loudness. In the draft the values are simulated.

## Source of an input (NMOS)

When an input comes from an NMOS receiver (a gateway, for example), its header shows what is really connected to that receiver: *From <sender>*, *No sender connected* or *Receiver disabled*. The tooltip names the receiver (the sink). The values come from IS-05 (active connection of the receiver) and IS-04 (the `subscription` of the receiver). Inputs that are native MXL flows show no line. **A new input without a source flow is registered in the NMOS registry as a receiver of this function.** Connect a sender to it with your NMOS controller (IS-05); the header then shows which one. Renaming the input renames the receiver, deleting the input removes it from the registry. In the draft nothing is registered yet, the values are demo data.

**Order of the channel header and the channel row:** both use the same order, meter, number, name, tags, listen button; in an input column from top to bottom, in an output row from left to right.

## Scenes

A scene stores the complete routing of all outputs. **Recall** sets it exactly: channels that the scene does not contain become unrouted. Outputs added after the scene was saved are cleared on recall. Scenes live in this browser until the backend stores them.

Every scene has a name for people and a **stable key** for machines. The key is made when the scene is first saved and does not change when you rename it. A chip in the header names the active scene and says who recalled it (**by UI** or **by API**). It turns amber with *changed* as soon as the routing differs from the scene.

### Scene API (for Sofie and other control systems)

A control system recalls a scene with one HTTP call, so the same scenes can be set from a Sofie rundown. The **API** button shows the address of the chosen scene:

```
POST http://<host>:<port>/api/v1/scenes/<key>/recall
```

The draft of the whole API is in `docs/api.md`. **The demo has no server.** In the dialog, **Simulate API call (demo)** runs the same recall that the server would run, and in the browser console `mxlCross.recall('<key>')` does it too. Then the chip shows *by API*.

## Settings

**Switch fade** (0 to 5 ms) is the fade when a crosspoint changes. 0 is a hard switch at the commit boundary. The value is stored for later; the draft has no audio engine.

## Theme and language

**Auto** follows the system setting, **Light** and **Dark** fix it. The choice is kept in this browser and also applies to this manual. Language switches the whole page.

## What is not there yet

- The backend: MXL flows, the audio thread, NMOS IS-04 and IS-05, the Channel Mapping API (IS-08) and the HTTP API with the scene recall.
- The real WebRTC listening.
- Real signal detection.
- Shared scenes and state on the server.

## Registry, CPU and tag filter

- The header chip **NMOS registry** shows when the last change was pushed (hover for the log). Add, rename, remark, channel labels, channel count and delete are pushed at once.
- The **CPU** chip shows the load of the function (demo: simulated).
- In the tag bar you can select **several tags**; the matrix shows the union. **All** clears the selection.

## Demo and backend

Opened from the function itself, the page works on the real state: every change is saved on the server and changes from other clients (scene recall by API, a second browser) appear at once. Opened anywhere else (file, preview) it is a demo with mock data in this browser. In both cases meters and listening are still simulated until the MXL integration is tested.

## Latency

The header shows the current delay as a range (one to two blocks, for example "Delay 5–10 ms"). It follows the block size of the running engine.

The matrix adds about **6 ms** of audio delay on average (measured with real libmxl: 240-sample blocks, source committing in real time, normal scheduling, 2 cores, no load).

| Measure | Min | Mean | Max |
| --- | --- | --- | --- |
| Added by the cross (input head to output head) | 240 samples (5.0 ms) | 288 samples (6.0 ms) | 480 samples (10.0 ms) |

- The delay comes from the block size (`MXL_COMMIT_SAMPLES`, default 240 samples = 5 ms) plus the lag `MXL_LATENCY_SAMPLES` that keeps reads behind the writer. A smaller block size lowers it and costs CPU.
- Not part of the number: the delay of the sender before the cross and of the receiver after it.
- Not measured yet: under load, with `SCHED_FIFO` on the platform, on real hardware. Treat 6 ms as the figure of a quiet test system until the platform test confirms it.
- Fixed per setting: the delay is the same for every routed channel, so channels stay in phase with each other.
