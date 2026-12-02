---
type: Gotcha
title: "Previews through Composed: the Figure bridge and the held-item skin gap"
description: "Viewer previews through Composed; the held-item skin gap (bowstrings, whip lashes) found by the before/after sweep"
tags: []
status: stable
generated: { by: agdb/0.2.0, at: 2026-11-29T01:03:59Z }
touches: [crates/mgv-stage/src/lib.rs]
asks:
  - Why are bowstrings missing in the viewer?
  - How does the viewer draw blueprints through Composed?
  - How do I sweep stock blueprints before and after a change?
  - Where does the viewer swing dangly meshes now?
fingerprint: v2-509bd8effda7bb95
created: 2026-11-29
author: august
---
Previews go through mg_preview's Composed (M5 commit C): the stage keeps a Figure per preview, one actor per composed model, written from instances_posed each step; dangly swing is the viewer's own on Composed's pose (FIGURES_SWING) until Composed swings. Sweep against the pre-C build: Composed hides every skin mesh in a held item (compose::without_skins), so stock bowstrings (wbwln_m_*) and whip lashes (wwhip_m_*), skins weighted to the item's own dummies, vanish (back since the toolset's 0d5fae9d; the toolset cites the client for them); the toolset's client finding only tested a held skin weighted to the skeleton. Tails with no tail node on the base (stock Tail 68, a horse, on the bodak and golems) are gone (the models have no such node; what the game draws was not checked). Sweeps must use one fixed camera per subject: mgv frames each picture to its subject, which hid 95 whole-body shifts (Composed plays a supermodel's animation at the chain's setanimationscale, 0.5.0 at the creature's own) and made a rider seem to rise. A mounted rider's shield goes at the same commit (pmh3 has no lforearm); unexplained as to the game. Sweep blueprints as a gallery from a list (list:FILE, a .utc name a line; since 2026-12-02), the second run from the first's manifest so the cameras are the same; extract the names with nwn_resman_extract -p .utc.
