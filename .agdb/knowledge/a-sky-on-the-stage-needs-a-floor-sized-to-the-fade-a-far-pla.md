---
type: Gotcha
title: "A sky on the stage needs a floor sized to the fade, a far plane, and texture-colored test skies"
description: "Why the stage draws a background-colored floor under a sky, how far it reaches, and why the far plane grows"
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-07T06:31:39Z }
touches: [crates/mgv-stage/src/sky.rs, "crates/mgv-stage/src/lib.rs:floor"]
asks:
  - why is there a floor under the sky
  - why does the sky horizon show a hard line
  - why does the shadow ground show an edge over a sky
  - why is my test skybox all white
fingerprint: v2-5fd716db70caa30b
created: 2026-12-07
author: augustaugur
---
- The Shadow ground is unseen only because it is drawn in the clear color. Over a sky, its edge showed against the sky's dark underside. Fix: a floor in the background color under the ground while a sky is on (`floor`, unlit, no shadows).
- The floor must NOT reach the sky's distance. skyfade1 is a bowl about 450 m around the sky's place. Its gradient runs from 17 m over to 22 m under the horizon, and it is solid below that. A floor out to 2000 m covered the gradient (a hard horizon line). `sky::floor_reach` stops the floor 0.1 rad under where the fade is whole, as the eye sees it, corners included.
- A sky box reaches about 1500 m. The orbit camera's far plane (20·distance + 100) clips it around small models, so `Stage::camera` raises far to `sky::SKY_FAR` while a sky is on. Use `stage.camera(&cam)`, not `cam.camera()`, when drawing.
- The sky's program takes the texture alone: an authored sky with diffuse/selfillum colors and no bitmap draws white. Give a test sky 1x1 TGAs (`stage.rs` `sky_box`).
- An egui ComboBox inside the Background popover closes the popover when it opens. The Sky row uses selectable labels.
