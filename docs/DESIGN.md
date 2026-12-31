# Design guideline

The cross follows the same design as aPlay: the **Modern** direction of [audio/ui](https://github.com/ouestlabs/audio-ui) (MIT, Ouest Labs; https://www.audio-ui.dev). The tokens (Zinc scale, one accent, hairline borders) and the rules 1 to 12 are those of `docs/DESIGN.md` in the aPlay repository. Only values and principles are used, no source code. The UI is one file without dependencies, CDN or build step.

Light, dark and automatic (follows `prefers-color-scheme`) are equal. Check both, and English and German. The choice is stored in `localStorage` (`mxl-audio-cross-theme`) and also applies to the manual window.

## What is specific to the cross

- **Matrix cells** are 28 px on a pointer device and 40 px on touch (`pointer: coarse`). aPlay asks for 40 px touch targets everywhere; a 28 px cell on a desktop is a deliberate deviation for density.
- **Crosspoint** is a ring; set = filled accent dot. The accent is only for selection and focus, never for a state.
- **Signal lamps** use the meter tokens: green signal, red clip, dashed amber ring for a missing source. It is a lamp, not a meter, so there are no zones.
- **Status** colours stay green (online) and red (missing).
- **Tags** are neutral chips; they carry no colour, so colour never means a tag.
- **Layout:** inputs (From MXL) are the columns on top, outputs (To MXL) are the rows below. **Fold arrows** are in the input header (top) and in front of the output name (left). A folded input is a 64 px column with the name written vertically; dots show the routes.
- **Active scene** is a chip; it turns amber (`--standby`) when the routing differs from the scene.
- **Dangerous actions** (delete, clear an output, delete a scene, reset) need a second press.
- **Parameter field** (`.pf`): arrows step (Shift large, Alt small), Enter and Escape, double-click on the name resets. Not done yet: scrubbing by dragging the name.

## Deviations to confirm

1. Cell size of 28 px (see above).
2. Output channel names are written vertically (10 px minimum, never shortened); input names run horizontally.
3. No scrub in the parameter field.
