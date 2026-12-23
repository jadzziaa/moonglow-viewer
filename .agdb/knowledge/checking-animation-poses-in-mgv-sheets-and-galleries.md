---
type: Gotcha
title: Checking animation poses in mgv sheets and galleries
description: How to tell an ignored animation from identical poses or automatic framing, and why gallery cache checks must apply the animation before stepping.
tags: []
status: stable
generated: { by: codex/gpt-6.3-astra, at: 2026-12-23T08:19:14Z }
touches: [apps/mgv/src/main.rs:sheet_and_gallery_match_render_at_the_requested_pose, crates/mgv-gallery/src/lib.rs:input_hash, crates/mgv-stage/src/subject.rs:Shown::play_animation]
asks:
  - Why do two mgv sheets look the same with different --anim values?
  - Why does mgv gallery keep a picture when I change the animation?
  - How can I check that --time advances a pose in a contact sheet?
fingerprint: v3-64d64d61d7f28e02.093bad9868b78aff.df689d9fddbc8fe1.72a335eaf09aad59
created: 2026-12-23
author: august
verified:
  - { by: codex/gpt-6.3-astra, at: 2026-12-23T08:19:25Z }
---

A sheet or gallery stages each item separately from `mgv render`. The shot carries time and frame rate. The animation belongs to the subject and must start on its base actor before the first step, including when redrawing a cached picture to verify it. Check the gallery manifest's `items[].info.playing` and reuse one output directory when changing only the animation.

For a stock check, use `t_door01` with `closed` and `opened1`. To check time, use `opening1` at 0 and 0.5 seconds. The held poses on `t_door03` and `t_door04` have identical keys for `opened1` and `opened2`. Compare a single tile with `--no-labels` to a render at the same size. In a synthetic test, rotating a triangle changes the picture, while moving the whole triangle can leave every pixel unchanged because the camera follows its bounds.
