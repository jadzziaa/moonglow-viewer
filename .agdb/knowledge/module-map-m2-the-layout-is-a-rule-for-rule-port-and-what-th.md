---
type: Decision
title: "Module map M2: the layout is a rule-for-rule port, and what the tests can and cannot say about doors"
description: "How mgv-map's layout matches the prototype exactly, where it departs, and why the door-pixel test compares a door with its mirror image."
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-12T08:24:54Z }
touches: [crates/mgv-map/src/layout.rs, apps/mgv/src/map.rs]
asks:
  - why does the module map layout give 4 of 10 and 16 of 27 lines fitting
  - "how is a map picture's pixel tested against a door's place"
  - "what does a layout file's at do to the other areas"
fingerprint: v2-e191b331dc5bf810
created: 2026-12-12
author: august
---
The layout (crates/mgv-map/src/layout.rs) ports tools/module-map-proto/build.mjs exactly, including its stable-sort tie breaks (west, east, south, north; entry first, then larger area, then module order) and Math.round's half-up. It gave the prototype's 4/10 and 16/27 fits and 1472x1472 and 4064x2400 sheets first try; keep those numbers pinned in tests/corpus.rs. Departures: a skipped area's links leave the map; a file's at is applied after the automatic layout (others do not follow it); manual links are lines that never fit and place nothing; unlinked stays off the sheet even with sheet = true. The door-pixel image test: not every door is drawn (invisible ones) and objects crowd the area, so it takes the drawn door farthest from the middle row and requires its window to differ 4 times more than its mirror image in y (that proves north is up and X/10*px, (H-Y/10)*px). Sheet text code is copied from mgv-gallery, not shared.
