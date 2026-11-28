---
type: Manual Page
title: Lighting and visual effects
description: Lighting a model as the game does (studio, area presets, custom area) and applying the game's visual effects and emitters to it.
tags: [manual, lighting, visual-effects]
generated: { by: claude-code/claude-opus-5-5, at: 2026-11-28T22:40:12Z }
---

# Lighting and visual effects

## Lighting

The view lights models as the game's enhanced lighting does: the sun or
moon, the model's own lights (switch them off under **Lighting**), tile
lights, fog, environment maps and EE materials. A creature lights what is
around it with its items' Light property, as the game does, and one
holding a torch raises that arm, the torch burning; the Model lights switch turns their
light off too. **Lighting** chooses:

- **Studio**: a neutral daylight on a plain background (pick its color
  with the swatch at the end of the 3D View's header). The default.
- **An area preset**: the area wizard's lighting schemes
  (`environment.2da`), by day or by night, with or without fog. Tiles'
  main lights take the scheme's colors.
- **Custom area**: the sun or moon's ambient and diffuse colors, the fog
  and the tile lights, as an area's properties hold them.

The sun and moon always come from the game's direction, behind a
placeable's front (placeables face −Y). Meshes whose material has no
ambient color, common in exported custom content, are black where the sun
doesn't reach, in the game as here. For pictures of such models the
command line can add a **key light** at the camera (`mgv render
--key-light 0.3`; see [The command line](05-command-line.md)).

## Visual effects

**Effects** lists the game's visual effects (`visualeffects.2da`).
Double-click one to apply it to what is shown: its models attach to the
head, the impact point or the ground, as the game attaches them: a
creature's `head` and `impact` nodes and its feet; a placeable's
`_head_hit`, `_impact` and `_ground` nodes; a door's `hhit`, `impc` and
`grnd`. A model whose hook the target lacks is not drawn, as in the game.
A model shown on its own is taken for a door by its classification, for a
creature if it stands or walks in the game's animations, and for a
placeable otherwise. The models play their impact then their duration: a
duration (`D`) or beam (`B`) effect goes on until it is removed, an
instant (`F`) or projectile (`P`) one plays once and is gone, as in the
game. **Remove** plays an effect's cessation; **Clear** takes all off.
Ground effects have a model per creature size, as the game takes them: a
large or huge target its own, else the medium one; a small or tiny target
the medium one too. The target's own size (a creature blueprint's, by its
appearance) is used unless you choose another.

Emitters run in every model: fountains, explosions, point-to-point beams,
lightning and chunks. Restart them with **Timeline › Restart**.
