---
type: Decision
title: "Module map prototype: the map camera, the bundle's file:// rules, and where the link rule lives"
description: "Why mgv area needed --map-scale for stitching, how the map camera stands in for an orthographic one, what a web bundle must avoid to open from file://, and which toolset function decides a transition's destination."
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-10T10:31:35Z }
touches: ["crates/mgv-stage/src/area.rs:map_camera", tools/module-map-proto/, docs/module-map-proposal.md]
asks:
  - Why can mgv area pictures not be stitched as they are?
  - How does the module map get an orthographic view without one in mg-render?
  - "What makes a web map bundle open from file:// without a server?"
  - Which object does the game take when several share a LinkedTo tag?
fingerprint: v2-ea10ef53e13a0913
created: 2026-12-10
author: augustaugur
---
## Decided (prototype, branch module-map, 2026-12-10)
- `mgv area` fits a perspective camera (fov 40 degrees) to what the tiles draw, twice, so every picture has its own scale and margin: not stitchable. `--map-scale PX` (hidden) draws exactly the area's grid (Width x Height tiles), straight down, north up, PX pixels a tile; a GIT position (x, y meters) is pixel (x/10*PX, (H - y/10)*PX).
- mg-render's Camera is perspective only. `map_camera` looks from h/2/tan(0.002) away with fov 0.004 rad and near/far = distance -/+ 200 m (OrbitCamera::camera()'s near of 1% of the distance would ruin depth precision), pitched 0.0005 rad off vertical because the view's up vector is Z. An orthographic camera is a request to the toolset (proposal section 6).
- Exteriors read better with --no-fade (roofs), interiors with fade and --exposure 1.5.
- A transition's destination: mg_edit::transition (leads_to, game_order): flags 1 a door, else a waypoint; among one tag the object loaded last (later area of Mod_Area_list, higher GIT index), never the linking object. mg-edit is not yet a viewer dependency.
- A bundle that opens from file://: data as a script (window.MODULE_MAP), no fetch, no ES modules, OpenSeadragon with drawer 'canvas' (the one checked from file://; WebGL was not tried) and tile sources as inline objects ('legacy-image-pyramid' levels). Checked in headless Firefox only.
- In a claude.ai artifact only a plain #name hash passes: the viewer keeps its own history (options.hash false) there.

## Watch out
- Headless Firefox's --screenshot fires at the load event, before OpenSeadragon has drawn: hold the load event open (an img from a local server that answers after some seconds) to see the map.
- The layout's edge hints contradict each other in real modules (4 of 10 fit in XP1-Chapter 1, 16 of 27 in Chapter2): draw the misfits, do not hide them.
