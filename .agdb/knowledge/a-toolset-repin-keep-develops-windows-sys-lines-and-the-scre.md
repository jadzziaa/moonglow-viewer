---
type: Gotcha
title: "A toolset repin: keep develop's windows-sys lines, and the screens are not byte-stable"
description: "How to move the toolset pin without cargo undoing the windows-sys correction, and which screen differences are run-to-run noise, not the toolset's"
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-14T00:39:26Z }
touches: [Cargo.lock, crates/mgv-ui/tests/screens.rs]
asks:
  - Why does cargo update -p mg-core change windows-sys in Cargo.lock?
  - "How do I check that a repin's lock diff is minimal?"
  - "Are the screens test's PNGs the same bytes from run to run?"
  - Is a screen difference after a repin caused by the toolset?
fingerprint: v2-b1549d000f34c617
created: 2026-12-14
author: august
---
Repin: `cargo update -p mg-core` re-resolves windows-sys for four crates (arboard and others) back to 0.52.0, undoing develop's correction (e3adebd, 0.60.2/0.61.2). The 5.25.0 repin shipped that by mistake: checking only `name`/`version` lines of the diff misses changed dependency lines. Do this instead: run the update to learn the new `tag=vX#commit`, then take develop's Cargo.lock and sed-replace the old `tag=...#commit` with it; check that every changed line of `git diff Cargo.lock` is a toolset `source = "git+...moonglow-toolset?tag=..."` line, and `cargo metadata --locked` accepts it. (This holds while the new tag adds no dependencies; if cargo's diff shows other changes besides windows-sys, keep those.)

Screens (`mgv-ui --test screens`): not byte-stable across runs at one pin. Two runs at v5.26.0 differed in 5 of 33: speckles on lit models (at most ~19/255 on a few hundred pixels: light-placeable exactly 240 px, texture 19 px max 12, narrow, popover) and the gallery stage, whose creature is caught at another animation time because pictures_made steps until the gallery's pictures are made (wall clock). To judge a repin, run the screens twice at the new pin and discount whatever also varies run to run; real changes are in panels/headers (e.g. 5.25.0's light theme, whole frame). The model/area/map renders from mgv (target/repin/render.sh) are byte-stable and the better check.
