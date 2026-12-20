---
type: Manual Page
title: Troubleshooting
description: Common problems (game not found, missing textures, differences from the game, compile failures, crashes) and what to do about them.
tags: [manual, troubleshooting]
generated: { by: codex/gpt-6.3-astra, at: 2026-12-20T13:07:23Z }
---

# Troubleshooting

**The game is not found.** Choose **File › Game Folder…** (the folder with
`data/nwn_base.key`), or set `NWN_ROOT` for `mgv`.

**A texture is missing (white or pink).** The Inspector says, for the
selected mesh, whether the game has each texture. Textures beside a model
opened from disk are found; others need their folder or hak added (**File
› Add Folder…**).

**The window stays blank or fails to open.** Try a different graphics
backend. For example, on Windows with an AMD card, set
`WGPU_BACKEND=vulkan` before starting the viewer. If your card supports
OpenGL, you can try `WGPU_BACKEND=gl`. See
[Getting started](01-getting-started.md) for the other choices.

**Some game shaders fail on Windows.** For Direct3D 12, keep
`dxcompiler.dll` beside both programs. The Windows installer supplies it.
The **Log** panel names the compiler. If an older driver needs FXC,
set `WGPU_DX12_COMPILER=fxc`. Some normal-mapped materials will then
use Moonglow's shader.

**A model looks different in the game.** Add the haks the module uses.
A hak can replace the game's lighting. With **Shaders** on, the viewer
uses the game's shaders, including the shiny water shader. That shader
can read the scene behind the water. If a shader fails to compile, the
log names it and Moonglow draws that material with its own shader.
With **Shaders** off, Moonglow uses its own shaders throughout.

**Hair or cloth moves differently.** Flexible parts of a model (dangly
meshes) move a step each frame. Their swing can vary with the frame
rate. For comparisons in `mgv`, use the same `--fps` for both renders.

**The view is slow the first time a model shows.** The game's shaders are
compiled the first time each is needed (Moonglow's shader draws until
they are) and kept for the next time; turn **Shaders** off to skip them.

**Compiling fails.** The log says which compiler ran and what it said.
The game's compiler cannot compile skin meshes (use nwnmdlcomp); nwnmdlcomp
refuses EE-only keywords and skins over 17 bones. If neither is found,
install neverwinter.nim's tools or Neverblender's, or put nwnmdlcomp on
`PATH`.

**Crashes.** A report is written to the viewer's data folder
(`~/.local/share/moonglow-viewer`, `%APPDATA%\Moonglow Viewer` or
`~/Library/Application Support/Moonglow Viewer`) as `crash-<time>.txt`.
