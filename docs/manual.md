# Manual

Guide to the MXL Audio Cross: an audio crosspoint matrix for MXL. It builds new audio senders from the channels of existing flows. It never mixes. German: [manual.de.md](manual.de.md).

> **Status:** first UI draft. It runs on demo data and has no backend yet. Routing, listening and the signal lamps are simulated. The sections below say what the finished function will do and what the draft does today.

## Quick start

1. **+ Input** adds a source: choose a flow from the registry (or none yet), give it a name and a remark.
2. **+ Output** creates a new sender: name, format (Mono, Stereo, LCR, 5.1, 7.1, 16 ch or Custom) and channel count.
3. Click a **crosspoint** (the circle where an input row meets an output column) to send that input channel to that output channel. Click again to clear it.
4. Use the **headphones** on a row or column header to listen to one channel.
5. Save the routing as a **scene** to recall it later.

## Concepts

- **Input.** An MXL audio flow (float32, 48 kHz) that the function reads. Its channel count is fixed by the flow.
- **Output.** A new MXL audio flow that the function writes and announces as an NMOS sender. Its channel count is fixed. A different count is a new output with a new flow and a new sender.
- **Crosspoint.** Connects one input channel to one output channel. **Every output channel has at most one source.** An input channel can feed any number of output channels. Output channels without a source carry silence.
- **No mixing.** Channels are copied, never added. That keeps the load small and the result bit-exact.
- **Missing input.** If an input flow is not delivered, the routed output channels carry silence and show a dashed lamp. The output keeps running.

## Header

| Control | What it does |
| --- | --- |
| **+ Input / + Output** | Add an input or an output |
| **Scenes** | Choose a scene, then **Recall** it. **Save…** stores the current routing, **Delete** removes the chosen scene (press twice) |
| Counter | Number of inputs, outputs and routed output channels |
| **Settings** | Switch fade and reset of the demo data |
| **Manual** | This manual in its own window |
| **Auto / Light / Dark** | Theme. Auto follows the system |
| **EN / DE** | Language |

## The matrix

- **Rows** are the channels of the inputs, grouped by input. The arrow on the right of an input header folds the group. A dot in a folded row shows which output channels the input feeds.
- **Columns** are the channels of the outputs, grouped by output. Every group header shows the name, the remark, the routed count (for example `9/16`) and the tags.
- Hovering a crosspoint highlights its row and column.
- **Keyboard:** Tab enters the matrix, the arrow keys move between crosspoints, Home and End jump to the first and last column, Space or Enter sets or clears the crosspoint.

## Inputs and outputs

- The **pencil** opens the editor: name, remark and the name of every channel. The channel count cannot be changed.
- **Delete** (red, press twice) removes the input or output. Routes that used it are cleared.
- The **x** in an output header clears all routes of that output (press twice).
- The status chip of an input shows **online** or **missing**. In the demo a click toggles it, so you can see how a missing input looks.

## Remarks and tags

- Every input and output has a **remark**. It appears under the name and as a tooltip.
- A **tag** marks a group of channels of one input or output, for example *Commentary* or *Hall*. Open it with the **tag** button, give the tag a name and a remark and pick its channels. A channel can have several tags.
- Tags show as chips on the channel rows (inputs) and in the group header with their channel numbers (outputs). The remark of a tag is its tooltip.

## Listening

The **headphones** on a channel header listen to that single channel, on an input or on an output. Only one channel plays at a time. The bar at the bottom names it and stops it.

In this draft the sound is a **test tone**. The finished function will use one WebRTC (WHEP) stream per listened channel, like the monitor of aPlay.

## Signal lamps

Every channel has a lamp: dark means no signal, green means signal, red means clipping (it stays for 1.5 s), a dashed amber ring means the source is missing. This is a light indicator, not a level meter. In the draft the values are simulated.

## Scenes

A scene stores the complete routing of all outputs. **Recall** sets it exactly: channels that the scene does not contain become unrouted. Outputs added after the scene was saved are cleared on recall. Scenes live in this browser until the backend stores them.

## Settings

**Switch fade** (0 to 5 ms) is the fade when a crosspoint changes. 0 is a hard switch at the commit boundary. The value is stored for later; the draft has no audio engine.

## Theme and language

**Auto** follows the system setting, **Light** and **Dark** fix it. The choice is kept in this browser and also applies to this manual. Language switches the whole page.

## What is not there yet

- The backend: MXL flows, the audio thread, NMOS IS-04 and IS-05 and the Channel Mapping API (IS-08).
- The real WebRTC listening.
- Real signal detection.
- Shared scenes and state on the server.
