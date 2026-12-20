---
type: Manual Page
title: Getting started
description: What Moonglow Viewer needs, the ways to open models and game resources, and how each file type is shown.
tags: [manual, opening, resources]
generated: { by: codex/gpt-6.3-astra, at: 2026-12-20T13:07:23Z }
---

# Getting started

## What you need

Moonglow Viewer reads the game's files from your installation of
Neverwinter Nights: Enhanced Edition. It finds the game where Steam
installs it; if yours is elsewhere, choose **File › Game Folder…** (the
folder with `data/nwn_base.key` in it), or set `NWN_ROOT` for the command
line. Without the game you can still open model files with their textures
beside them.

The 3D view needs a graphics card with Vulkan, Metal, Direct3D 12 or
OpenGL 3.3. The viewer prefers Vulkan on Linux and Metal on macOS.
On Windows it prefers Direct3D 12 for AMD cards and Vulkan for others.
It tries OpenGL automatically only if it finds no suitable hardware
adapter on the usual backends. The **Log** panel names the adapter and
explains the choice.

To choose yourself, set the environment variable `WGPU_BACKEND` to
`vulkan`, `dx12`, `metal` or `gl` before you start the viewer or `mgv`.
See [Troubleshooting](06-troubleshooting.md) if the window stays blank.

## Opening things

- **File › Open…** (Ctrl+O), or drop a file on the window, or name it on
  the command line: `moonglow-viewer path/to/model.mdl`.
- **Resources**: everything the game has, in the game's load order. Type
  part of a name, pick a kind (models, creatures, textures, blueprints,
  walkmeshes, materials) and click one to open it; then ↑ and ↓ step
  through the list, opening each in turn (Page Up, Page Down, Home and End
  jump).
- **Creatures** in Resources lists `appearance.2da`: click a row to
  see that creature bare; the Inspector then changes its gender,
  phenotype, head, body parts, colors, wings and tail.
- **Gallery** (the button beside the count in Resources): the same list
  as pictures, to choose by eye; double-click one to open it. See
  [The window](02-the-window.md).

A file opened from disk brings its folder along: textures, materials and
supermodels beside it win over the game's, as an override folder would.
**File › Add Folder…** and **File › Add Hak, Module or ERF…** put more
folders and archives above the game; the viewer remembers them.

## What it opens

| File | Shown as |
| --- | --- |
| `.mdl` (compiled or ASCII) | The model, playing what the game plays for its kind (a creature's pause, a placeable's default, a visual effect's as if fired at a spot on the ground: its impact once, held at its end, or where it has none its duration looped) |
| `.wok`, `.pwk`, `.dwk` | The walkmesh |
| `.tga`, `.dds`, `.plt` | The texture, with its mip levels, channels and TXI; a PLT with its layers colored |
| `.utc`, `.uti`, `.utp`, `.utd` | The creature, item, placeable or door, assembled as the game shows it |

Nothing you open is changed on disk unless you save it.
