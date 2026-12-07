---
type: Decision
title: "Backdrop and transparency by drawing on black and mid-gray, not a renderer change"
description: "Why the Viewer's background texture (and V6 transparency) composites two renders instead of changing mg-render, and why the second color is mid-gray."
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-07T05:50:25Z }
touches: [crates/mgv-stage/src/backdrop.rs, crates/mgv-stage/src/render.rs]
asks:
  - How does the Viewer draw a texture behind the model?
  - Why does the background texture need two renders?
  - Why mid-gray and not white for the coverage drawing?
  - Where would a transparent PNG get its alpha?
fingerprint: v2-fcc8d5b3bbb4ff73
created: 2026-12-07
author: augustaugur
---
mg-render clears its target to Scene.background and has no public way to draw under the scene; Scene.sky belongs to the skybox (V2). So Viewport::draw_over draws the stage twice, on black and on mid-gray 128/255, each with its ground in that color (Stage::scene_on keeps a ground model per color), and backdrop::Layers composes color + (1 - coverage) * picture, where coverage = 1 - max-channel(gray - black) / gray.

Watch out:
- White was tried first: an additive glow saturates at 255 on white, coverage then reads high and the texture shows dark under the glow. Mid-gray and the max channel fix all but glows brighter than the gray in every channel.
- The ground is drawn in the background color, so with this method it becomes transparent and only its shadow remains (black on black, darker on gray).
- The black drawing is the premultiplied color, and the coverage is the alpha: the same two drawings give a transparent PNG (V6) with no renderer change.
- Cost: two renders, only while a backdrop is set. Every Toolset picture is unchanged.
