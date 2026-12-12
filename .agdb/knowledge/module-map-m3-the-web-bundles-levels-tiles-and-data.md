---
type: Decision
title: "Module map M3: the web bundle's levels, tiles and data"
description: "How the bundle's picture levels map onto OpenSeadragon's levels, why a large area has a tile source of its own, and what graph.js holds."
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-12T08:39:38Z }
touches: [crates/mgv-map/src/bundle.rs, crates/mgv-map/assets/viewer.js]
asks:
  - "How are an area's picture levels and tiles named and read by the page?"
  - "Why does a bundle's graph.js carry pictures that a graph-only graph.json lacks?"
  - How does the module map page work when the address hash is refused?
  - Where is the picture format chosen for the module map bundle?
fingerprint: v2-ff7cfaf308b04b71
created: 2026-12-12
author: august
---
- One function picks the picture format: mgv_map::bundle::encode returns (bytes, extension). It is PNG until the owner rules MM-12. Every file name and graph.js's pictures[resref].levels[].file carry the extension; the page never assumes one.
- Levels: step 1, 2, 4 (at most 3; a level only while the full width is at least 192 times the step); sizes ceil(W / step), from the area flattened over black. A picture with a side over 4096 px is cut into 512-px tiles on every level: a/RESREF/STEP/COL_ROW.EXT, listed row by row in levels[].tiles.files.
- OpenSeadragon (read in the unminified 6.1.1): a custom tile source (an object with getTileUrl) takes width, height, tileSize, minLevel 0, maxLevel n-1. Level k has scale 1/2^(maxLevel-k) and ceil(scale * dim / tileSize) tiles, so the page maps level k to levels[n-1-k]. Untiled areas use legacy-image-pyramid with the files smallest first.
- graph.json and graph.js hold one value in a bundle run: graph, layout and pictures. A graph-only or png-only graph.json has no pictures, and the page then says there is nothing drawn.
- Links are in meters, y up; the page converts with its own area's height (x/10, H - y/10) for both ends, and takes the lines' fits from layout.lines by the link's index in the flat list. The graph view's positions are computed in the page, not stored.
- The hash is only a mirror: the page has its own history stack and Back button. A write to location.hash that does not stick (a claude.ai artifact allows a plain #name only) is retried as #RESREF and then dropped.
- The viewer was never opened in a browser here; it ran under node with a stub DOM and OpenSeadragon on real graph.js files. The tiled tile source ran in no browser at all.
