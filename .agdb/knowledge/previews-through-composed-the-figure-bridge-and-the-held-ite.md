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
Previews go through mg_preview's Composed (M5 commit C): the stage keeps a Figure per preview, one actor per composed model, written from instances_posed each step; dangly swing is the viewer's own on Composed's pose (FIGURES_SWING) until Composed swings. Sweep against the pre-C build: Composed hides every skin mesh in a held item (compose::without_skins), so stock bowstrings (wbwln_m_*) and whip lashes (wwhip_m_*), skins weighted to the item's own dummies, vanish though the game draws them; the toolset's client finding only tested a held skin weighted to the skeleton. Tails with no tail node on the base (stock Tail 68, a horse, on the bodak and golems) are correctly gone. Galleries do not take .utc folders: sweep blueprints with mgv render one by one (about 0.15 s each); extract the list with nwn_resman_extract -p .utc.
