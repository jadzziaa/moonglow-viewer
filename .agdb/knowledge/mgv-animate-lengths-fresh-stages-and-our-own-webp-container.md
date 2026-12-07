---
type: Decision
title: "mgv animate: lengths, fresh stages, and our own WebP container"
description: "How mgv animate decides each file's length, why it restages per animation, and why WebP animation is written by hand over image-webp"
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-12-07T07:08:13Z }
touches: [crates/mgv-stage/src/animate.rs, crates/mgv-stage/src/movie.rs, "apps/mgv/src/main.rs:animate_one"]
asks:
  - why does the campfire animation file last longer than the animation
  - why not use webp-animation or libwebp
  - why is each animation staged again
  - where do test files go in the viewer
fingerprint: v2-964f4f83740e2d9e
created: 2026-12-07
author: augustaugur
---
- One file per animation (owner ruling V1-set A, 2026-12-07); no combined file.
- Each animation is drawn on a stage set up anew (staged_on with --anim), so no transtime blend or particles carry over: frame i equals `mgv render --anim A --time i/fps`.
- Lengths: animation as made; effect = per actor, current + queued plays (Player gives every queued play the player's speed, not the Play's own); emitters = longest lifeExp, filled that long first. With emitters, an animation's file lasts max(length, life), the fill rounded to whole loops of the animation. The campfire's on/off are one-frame poses: without this, the files were empty single frames.
- WebP: image-webp (pure Rust) encodes each frame lossless; we write VP8X/ANIM/ANMF ourselves (full-canvas frames, no blend flag 0x02). webp-animation needs libwebp's C build, which would complicate Windows, macOS, and Flatpak. image-webp also has a lossy encoder (EncoderParams::use_lossy), for a later --quality.
- mg_testkit::test_output() resolves against the Toolset's cargo git checkout from a Viewer crate: use `env!("CARGO_MANIFEST_DIR")/../../target/test-output` in Viewer tests.
- An egui ComboBox is fine in panels but closes the Background popover; see the sky note.
