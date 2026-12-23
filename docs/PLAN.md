---
type: Plan
title: 'Moonglow Viewer: Plan'
description: The plan of Moonglow Viewer with its current status - what it does, the landscape of other tools, principles, architecture, phases, testing tiers, packaging and release, licensing.
tags: [plan, architecture, testing, release]
generated: { by: codex/gpt-6.3-astra, at: 2026-12-23T08:22:16Z }
sources:
  - id: toolset-526
    resource: https://github.com/jadzziaa/moonglow-toolset/tree/v5.26.0
    title: mg-uikit header.rs and popover.rs, and vendor/egui_dock/MOONGLOW.md
  - id: viewer-526
    resource: git:e3adebd..4a7e2a0, Cargo.toml and Cargo.lock
  - id: toolset-527
    resource: https://github.com/jadzziaa/moonglow-toolset/compare/v5.26.0...v5.27.0
    title: Toolset v5.26.0 to v5.27.0, the crates and vendor folders
  - id: toolset-528
    resource: https://github.com/jadzziaa/moonglow-toolset/compare/v5.27.0...v5.28.0
    title: Toolset v5.27.0 to v5.28.0, the crates and vendor folders
  - id: toolset-529
    resource: https://github.com/jadzziaa/moonglow-toolset/compare/v5.28.0...v5.29.0
    title: Toolset v5.28.0 to v5.29.0, the crates and vendor folders
  - id: toolset-530
    resource: https://github.com/jadzziaa/moonglow-toolset/compare/v5.29.0...v5.30.0
    title: Toolset v5.29.0 to v5.30.0, the crates and vendor folders
  - id: toolset-531
    resource: https://github.com/jadzziaa/moonglow-toolset/compare/v5.30.0...v5.31.0
    title: Toolset v5.30.0 to v5.31.0, the crates and vendor folders
  - id: toolset-533
    resource: https://github.com/jadzziaa/moonglow-toolset/compare/v5.31.0...v5.33.0
    title: Toolset v5.31.0 to v5.33.0, including materials and dangly meshes
  - id: dxc
    resource: https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.9.2609
    title: The x64 DirectX Shader Compiler used by the Windows installer
  - id: gallery-528
    resource: crates/mgv-ui/tests/screens.rs, pictures_made and gallery_panel
    title: How the gallery test advances the animation before each capture
---

# Moonglow Viewer: Plan

Moonglow Viewer is a standalone, cross-platform model viewer for Neverwinter
Nights: Enhanced Edition, a sibling of [Moonglow Toolset](https://github.com/jadzziaa/moonglow-toolset).
It opens every visual resource type the game uses and lights it the way the EE
client does, with emitters and visual effects running. It decompiles and
compiles models in one click, edits a model's ASCII source with live reload,
and runs headless for batch renders and galleries. It is written in Rust with
an egui interface and a wgpu renderer, and licensed GPL-3.0.

Decisions taken (2026-10-01):

| Topic | Decision |
| --- | --- |
| Language / UI | Rust (stable, 2024 edition), egui with eframe on wgpu |
| Renderer | The toolset's `mg-render` (EE "enhanced lighting", matched to the client), extended here with overlays, picking and debug views (§4.5) |
| Code reuse | The toolset's crates as a git dependency, pinned in `Cargo.lock`. Viewer work stays in this repository; changes the toolset itself needs are proposed in §10 and landed there when the owner says so (the first set landed 2026-10-01) |
| Model tools | A native decompiler by default; nwnmdlcomp and the game's own model compiler as external back ends; a native compiler later (§4.6) |
| Platforms | Linux, Windows, macOS; the toolset's release targets: AppImage, Flatpak, Windows installer, universal macOS app (§7) |
| Licence | GPL-3.0-only (§8) |
| Oracles | The game install, nwnmdlcomp, the game's model compiler, the game client (sandboxed), neverwinter.nim |

## Status

| Phase | State |
| --- | --- |
| 0 Bootstrap | Done: workspace on the toolset's crates (git, at a toolset release tag; the commit in `Cargo.lock`), lint and format settings as the toolset's, CI on three systems, the plan, `CLAUDE.md` |
| 1 Headless core | Done: `mgv-library` (the game's load order with the opened folder, added folders and archives, editor buffers above; model cache; file watching), `mgv-stage` (actors with play-once, sequences, transitions over `transtime` and attachments, particles, dangly meshes, model lights, the camera, offscreen rendering, deterministic), `mgv render`, `mgv info`. Exit met: a game placeable with emitters renders the same twice; authored models' animation, attachment and reload are tested |
| 2 The application | Done: docked window (3D view, ASCII, texture, resources, nodes, inspector, animation, effects, lighting, log), the orbit camera with framing and views, opening files (dialog, drop, command line) and game resources, creatures by `appearance.2da` row with their look editable, settings kept, crash reports, the manual built in (Help, F1). `egui_kittest` flows cover opening, hot reload, decompiling, saving, creatures and effects |
| 3 Model tools and the ASCII editor | Done but the native compiler (Phase 9): the native decompiler (all 25,597 binary models in the game read back the same, in 6 s; on a sample of 69, nwnmdlcomp's decompile agrees and nwnmdlcomp compiles ours back to the same model), diagnostics checked on the game's 7,235 ASCII models, the outline, the nwnmdlcomp and game-compiler back ends (background jobs, Compile and View), a virtualized editor (0.2 ms idle and 0.25 ms per keystroke at any size; `TextEdit` took 186 ms and 609 ms on `a_ba`), hot reload on edit and on file change, cursor and selection in step with the view. The game's compiler, run in the toolset's client sandbox, compiles the native ASCII of five sample models (placeable, tile, door, effect, animated self-illumination) back to the original model |
| 4 Every visual file type | Done: models, walkmeshes (alone, on their model, and a model's own as an overlay), TGA/DDS/PLT textures with mip levels, channels, TXI and PLT colours, MTR materials on a sphere with their slots and parameters, tilesets (tiles listed, each shown on a click), blueprints (UTC, UTI, UTP, UTD), creatures by appearance row, haks, modules and folders. Not yet: SET tile groups and door placement shown together |
| 5 Lighting, overlays and debug views | Mostly done: studio, `environment.2da` and custom area rigs (day, night, fog, tile main lights from `lightcolor.2da`), overlays drawn in 3D against the scene's depths, faint where it hides them (walkmesh faces by surface material, wireframe, normals; the grid and axes hidden behind models; the node tree and the selection over everything), picking by ray against posed meshes. To do: debug views (unlit, normals, UV checker), skyboxes |
| 6 Emitters and visual effects | Mostly done: every `visualeffects.2da` row with a model applies (503, at three sizes) on hooks found by the target's kind, impact then duration, cessation on removal, from the window and `mgv render --vfx`. To do: `progfx.2da` (beams, node attachments, lights, glows) |
| 7 Batch rendering and galleries | Done: `mgv gallery` over name patterns, 2DAs (placeables, appearance, visualeffects, doors), haks and folders; `index.html` and `manifest.json`, deterministic; re-runs skip unchanged items (all 1,289 placeables render in about 7 s at 256²; an unchanged re-run takes 3 s); `mgv turntable` (animated PNG or frames) |
| 8 Hardening and release | In progress: packaging (the icon; the AppImage, 12.3 MB, built here and its command line run; the Flatpak bundle, 6.8 MB, built here; the Windows installer and macOS app built by the release workflow), the release workflow, the user manual; releases 0.1.0 and 0.1.1 on toolset 0.4.0, 0.1.2 on 0.7.0, 0.1.3 to 0.1.6 on 1.16.1, 0.1.7 and 0.1.8 on 1.20.5, 0.2.0 on 2.0.0, 0.2.1 on 2.8.0, 0.2.2 and 0.2.3 on 3.4.0, 0.3.0 and 0.3.1 on 3.14.0, 0.4.0 on 5.4.0, 0.5.0 on 5.5.0, 0.6.0 on 5.7.0, 0.7.0 on 5.18.0, 0.7.1 on 5.19.0, 0.8.0 on 5.19.0, 0.9.0 and 0.9.1 on 5.21.1, 0.10.0 on 5.24.0, 0.10.1 on 5.26.0, 0.11.0 and 0.11.1 on 5.33.0. To do: try the Windows and macOS packages on their systems, performance budgets in CI |
| 9 Native compiler | Done (stages A to D, §5): `mgv compile` and the window compile in process, every kind of model, skins of up to 64 bones, as the game's compiler does and keeping part numbers; every model in the game compiles back to itself, and the client draws the results as the originals. It showed that the game binds supermodel animations by part number |

## 1. What it does

### 1.1 Resources it shows

| Resource | What the viewer shows | Read by |
| --- | --- | --- |
| MDL, binary and ASCII | Every node type (trimesh, skin, danglymesh, animmesh, aabb, emitter, light, reference, dummy, camera), animations with the supermodel chain, events, classification | `mg-mdl` |
| WOK, PWK, DWK | Walkmeshes, faces coloured by `surfacemat.2da`; on their own or over the model of the same name (placeable use points, door open/closed states, tile walkmeshes) | `mg-mdl` (they are ASCII-model shaped) |
| TGA, DDS (BioWare and standard) | The image with its mip levels, channels and alpha, its TXI, and where the game would find it (the layer) | `mg-image` |
| PLT | The ten layers coloured from the `pal_*` palettes, with a colour picker per layer as the toolset's | `mg-image` |
| TXI, MTR | The settings as the game applies them; an MTR's slots and parameters, previewed on its model or on a sphere | `mg-image` |
| Blueprints (UTC, UTI, UTP, UTD) | The object assembled as the game shows it (part-based creatures with equipment, wings and tails; items; placeables with lights; doors) | `mg-preview` |
| 2DA rows | A creature by `appearance.2da` row (phenotype, body parts, colours chosen in the viewer), placeables, doors, item models, `visualeffects.2da` rows | `mg-preview`, `mg-2da` |
| SET | A tileset's tiles listed with their models, doors and walkmeshes | `mg-set` |

Counts in the base game (89.8193.37-17): 32,832 MDL (25,597 binary, 7,235
ASCII), 13,118 WOK, 1,090 PWK, 249 DWK, 28,231 TGA, 6,737 DDS (all BioWare
DXT1/DXT5 but one), 1,565 PLT, 734 TXI, 7 MTR (68 more in `doiwd.hak`, good
PBR test content), 33 SET.

Where resources come from: the game's load order (keys, override,
development), haks, modules and ERFs, and loose folders. Any file opened from
disk brings its folder along as the top layer, so a model next to its textures
shows with them.

Not shown: movies (WBM; EE does not load BIK) and sounds, GUI layouts (GFF
without geometry; GUI *models* are MDLs and are shown), and KTX textures
(ETC2, for mobile; none in the base game; `mg-image` does not read them
yet). Shaders (SHD) are run since the toolset's 2.0: the game's own, a
hak's replacements of them and an MTR's `customshaderVS/FS`, compiled on
the user's machine (`mg-shader`), with Moonglow's own shader for what does
not compile and with the switch off (§10).

### 1.2 What it does with them

- **EE lighting.** The client's enhanced lighting from the toolset's renderer:
  area sun and moon, model and tile lights (`lightcolor.2da`), fog, skyboxes,
  environment and cube maps, MTR maps. Lighting rigs (§4.3) choose between a
  neutral studio light and the game's own area lighting.
- **Emitters and visual effects.** Every emitter type the renderer simulates
  runs in the viewer; visual effects from `visualeffects.2da` attach to a
  creature's hooks and play their impact, duration and cessation (§4.4).
- **One-click model tools.** Decompile a binary model to ASCII, compile ASCII
  to binary, and compile-and-reload, through the back end the user picks
  (§4.6).
- **ASCII editor with hot reload.** The decompiled (or original) ASCII opens
  beside the 3D view; every edit, and every change made to the file by another
  program, reloads the model in place, keeping the camera, animation and
  selection (§4.7).
- **Headless.** The command-line tool renders stills and turntables, builds
  galleries (thumbnails with an HTML index and a JSON manifest), decompiles
  and compiles, and reports model information as JSON (§4.8).

## 2. Landscape

Model viewers for NWN today (surveyed in the toolset's
`docs/research/prior_art.md`): NWNExplorer (Windows, legacy fixed-function
rendering), Borealis MDL (C++/Qt, GPL-3.0, binary and ASCII with a
decompiler), dunahan's three.js web viewer (MIT; PBR through three.js, not EE
parity), rollnw's client (C++, viewer-first) and Neverblender (Blender import
and export). None reproduces EE's lighting, none edits ASCII with live reload,
and none renders headless galleries. The toolset's renderer already matches
the client's lighting within 1/255 per region on its reference scenes; the
viewer builds on it.

## 3. Principles

The toolset's principles, applied to a viewer:

1. **Lean.** Reuse the toolset's crates instead of copying them; few
   dependencies; one GPU device per process; small crates with one job each.
2. **Modern.** Current stable Rust, wgpu and egui; EE formats (MTR, PBR maps,
   EE skins, normals and tangents in ASCII) are first-class, not afterthoughts.
3. **Performant.** Memory-mapped archives, models parsed once and cached by
   name, textures decoded on first use, work done off the UI thread where it
   is slow (galleries, external compilers). Budgets are tested (§6).
4. **Compatible.** The engine is the reference. ASCII the viewer writes loads
   in the game, in nwnmdlcomp and in Neverblender; what it renders matches the
   client; resources resolve in the game's load order.
5. **Headless first.** Everything the window does is a call into a UI-free
   crate: the window renders and issues calls; the command line and tests use
   the same calls.
6. **Game data is never shipped.** The viewer reads the user's install at run
   time; test fixtures contain only data we author. Beamdog's shaders are
   game data too: the renderer reimplements their lighting, and their text is
   never copied into the repository or the packages.
7. **Never write where the user did not ask.** Nothing is written to the game
   install or the NWN user folder unless the user picks it as a destination;
   decompiled and compiled files go next to their source or to a folder the
   user chose. Hot reload never touches the file on disk; only Save does.
8. **Deterministic output.** The same input gives the same bytes: galleries,
   decompiled ASCII and rendered images (particles use a fixed seed and fixed
   time steps).
9. **Parsers never panic.** Bad input gives a message, never a crash; the
   viewer keeps showing the last model that loaded.

## 4. Architecture

A Cargo workspace on top of the toolset's crates. A crate depends only on
crates above it in this table.

| Crate | Responsibility |
| --- | --- |
| toolset: `mg-core`, `mg-2da`, `mg-gff`, `mg-erf`, `mg-key`, `mg-set` | Formats |
| toolset: `mg-mdl`, `mg-image` | Models (binary and ASCII readers), textures, TXI, MTR |
| toolset: `mg-resman`, `mg-rules` | The game's load order; 2DA and talk-table data |
| toolset: `mg-render`, `mg-preview` | The renderer (lighting, animation, skinning, dangly meshes, particles); blueprint previews |
| `mgv-mdl` | The external compile and decompile back ends (nwnmdlcomp, the game's own compiler). The native compiler, the ASCII writer (decompiler), diagnostics, the outline and the keyword tables were made here and are the toolset's `mg-mdl` since its 1.20.5 (§10.1) |
| `mgv-library` | Where things come from: the install, extra folders, haks, modules and the opened file's folder as layers; editor buffers as an in-memory layer; file-type detection; watching files for changes; caches of parsed models |
| `mgv-stage` | What is shown, without a window: actors (model instances with their animation, particles, dangly meshes and lights) hanging from each other's nodes; blueprints, 2DA rows and visual effects turned into actors; lighting rigs; walkmeshes; the overlay renderer and picking; the camera; stepping time; offscreen rendering of stills and turntables |
| `mgv-gallery` | Batch rendering: a selection of resources to images, an HTML index and a JSON manifest |
| `mgv-map` | The module map: a module's areas and the links between them (doors, triggers, scripted jumps) as the game resolves them, their layout on one sheet, and the web bundle (§10.26) |
| `mgv-ui` | The egui application |
| `apps/moonglow-viewer` | The GUI |
| `apps/mgv` | The command-line tool |

Tests use the toolset's `mg-testkit` (corpus locator, oracle tools, the GPU
lock).

### 4.1 The library

`mgv-library` builds a `mg_resman::ResMan` for the session: the game's layers
(`ResMan::for_game`), then haks and modules the user adds, then extra folders,
then the opened file's folder (priority 99, class Directory, so its textures
beat override's), then an in-memory layer holding editor buffers (above
everything). Opening `C:\work\foo.mdl` therefore finds `foo.tga` and `foo.mtr`
beside it, and editing `foo.mdl` in the viewer shows the edit without saving.

Parsed models are cached by name. A change (an edit, a file written by another
program, a layer added) invalidates what depends on it: the model, its
supermodels, its textures (`Renderer::clear_textures`), and the 2DA cache
(`GameData::invalidate`). Files are watched with the platform's notifications
(`notify`), debounced.

File types are detected by extension and checked by content (binary models
start with four zero bytes; DDS, TGA and PLT headers), so a misnamed file
still opens as what it is.

### 4.2 The stage

A stage is a tree of actors. An actor is a model instance with:

- its model (`GpuModel`) and the animations of its supermodel chain;
- an animation player: the current animation, time, speed, looping or once
  (the renderer's `pose` always loops, so play-once clamps the time), and an
  optional transition (`transtime`) blended from the previous pose;
- its particles (`mg_render::particles::Particles`), dangly state, mesh state
  (animated alpha, self-illumination, animmesh vertices) and lights;
- where it hangs: another actor's node (by name) with a scale, or the world.

A plain model is one actor. A blueprint or 2DA row becomes a base actor and
its parts (from `mg_preview::Preview`; unlike the toolset's `Composed`, every
part gets its own particles and dangly state). A visual effect becomes actors
hanging from the target's hook nodes. Stepping the stage by `dt` advances
every actor and produces a `mg_render::Scene` plus the overlay geometry.

Time is explicit (`step(dt)`), so headless renders choose their frame times
and the window feeds its frame time.

### 4.3 Lighting rigs

A rig turns into the scene's area light, point lights, fog, background, sky
and environment map:

- **Studio** (default): a neutral key light from the front-left, soft ambient,
  a neutral background; the model's own lights on.
- **Area**: sun or moon ambient and diffuse, fog and sky from an
  `environment.2da` row (or values typed in, as an area's properties hold
  them), for day, night, dawn and dusk; tile main and source lights coloured
  from `lightcolor.2da`.
- **Custom**: any of the above plus extra point lights placed in the view.

The model's light nodes (with their animated colour and radius) light the
scene unless switched off; up to `MAX_LIGHTS` (32) per draw by priority and
distance, as the renderer chooses them.

### 4.4 Visual effects

`visualeffects.2da` rows attach their models to the target's hooks
(nwn.wiki, Model Special Nodes):

| Column | Creature | Placeable | Door |
| --- | --- | --- | --- |
| `Imp_HeadCon_Node` | `head` | `<name without its first 4 characters>_head_hit` | `hhit` |
| `Imp_Impact_Node` | `impact` | `_impact` | `impc` |
| `Imp_Root_{S,M,L,H}_Node` | `root`, by `appearance.2da` `SIZECATEGORY` (1–2 S, 3 M, 4 L, 5 H) | `_ground` | `grnd` |

`Type_FD` is F (instant), D (duration), P (projectile) or B (beam); the
`Ces_*` columns are unused in the shipped table. A model plays `impact`,
then loops `duration` (D rows), and plays `cessation` when the effect is
removed; instant ground effects last about 2 s, and emitters in rows other
than D and B stop after about 1 s. `conjure01`, `cast01` and `travel01`
models play those (toolset `notes_models.md` C1.7). `OrientWithObject`
rows follow the hook's rotation, others only its position.

The target is the opened model or a stand-in creature (any `appearance.2da`
row). Programmed effects (`progfx.2da`, types 1–13) come in later, the
useful ones first: beams (type 7: the beam model's point-to-point and
lightning emitters aimed at a second actor's `impact` each frame), node
attachments (12), lights (4: `fx_light_clr` with an animation such as
`White_10m`), envmap, glow, colour pulse and alpha cycle (2, 3, 5, 6), and
freezing animation (13). Sounds and screen shake are not played.

### 4.5 Overlays, picking and debug views

`mg-render` draws the lit scene into targets the viewer owns, then the viewer
draws overlays into the same targets with its own pipeline (lines, points and
translucent faces): the ground grid and axes, bones and hook nodes, normals,
wireframe, bounding boxes, walkmesh faces by surface material, light radii,
emitter gizmos and the selection outline.

The renderer keeps its depth buffer (§10), so the overlays (`mgv_stage::overlay`)
are tested against the scene: what it hides shows at 30%, so a walkmesh
under a floor or bones inside a body are still seen; the node tree and the
selection's box show over everything; names and node markers are painted on
top. The viewer poses meshes on the CPU (rest pose, animation, skinning,
animmesh and dangly vertices) for the overlays' geometry and for picking:
the mouse ray against the posed triangles selects the node, which selects
it in the outliner and the ASCII editor.

Debug views: lit (default), unlit textures, the material's diffuse colour
(`DebugView::MaterialDiffuse`), normals as colours, and UV checker.

### 4.6 Model tools

Decompile and compile go through back ends:

| Back end | Decompile | Compile | Where | Notes |
| --- | --- | --- | --- | --- |
| Native | ✓ (default) | Phase 9 | All platforms, in process | Writes ASCII from `mg-mdl`'s model of a binary file: lossless for what binaries hold |
| nwnmdlcomp | ✓ | ✓ | Linux (32-bit build), Windows | Torlack's compiler (BSD), found in `NWN_TOOLS_BIN` or on `PATH`. Predates EE: drops `normals` and `tangents`, drops `materialname` and `renderhint` silently (the viewer refuses, as Neverblender does), stores Bézier keys in a layout the game reads differently (refused too), takes only 0 and 1 for `spawntype` (EE-compiled models hold −1: given to it as 0, drawn alike), and allows 17 bones per skin (EE: 64). Decompiles EE-compiled models correctly. Always exits 0; errors are `Error:` lines |
| Engine | — | ✓ | Linux, Windows, macOS (the game ships `nwmain` for all three) | The game's own compiler: `nwmain -userdirectory SCRATCH compilemodel RESREF` with the model staged in the scratch user directory's `development/`, the result collected from `modelcompiler/`. Keeps EE features. Needs an OpenGL context: on Linux it runs inside `gamescope --backend headless`; elsewhere a window opens briefly. Cannot compile skin meshes from the command line. Success is the log's "Successfully compiled model" plus a fresh file. A scratch user directory always, never the real one |

Compile picks a back end per model the way Neverblender's `nwn_compile.py`
does (engine unless the model has skin meshes, else nwnmdlcomp), unless the
user chose one. Outputs go next to the source (`compiled/`) or to a chosen
folder; nothing is overwritten without asking. Compiler messages go to the
log with their lines.

Decompiled ASCII follows nwnmdlcomp's layout (Neverblender reads it), with
EE fields (`materialname`, `renderhint`, `normals`, `tangents`, Bézier keys)
kept where the source has them: the game's compiler stores `materialname`
in the `texture3` slot and generates tangents for a `renderhint`, which
`mg-mdl` reads back. Self-illumination is written under both spellings,
`setfillumcolor` (the only one nwnmdlcomp compiles) and `selfillumcolor`
(the only one the game's compiler keeps; found by compiling in the game),
at rest and keyed; each compiler skips the other's.

### 4.7 The ASCII editor and hot reload

The editor shows an ASCII model with highlighting (keywords by node type,
numbers, comments), the node outline, diagnostics and search. Edits reload the
model after a short pause (debounced, ~150 ms): the buffer goes into the
library's in-memory layer, the model is parsed again (`a_ba`, the game's
largest ASCII model at 126,000 lines, parses in 41 ms), and the stage swaps
the actor's model, keeping camera, animation, time and selection.

`mg-mdl`'s reader is as lenient as the game (it skips what it does not know
and never fails); its source map places every node of the model it reads,
which keeps the cursor and the selection in step even where names repeat.
Diagnostics come from a pass of its own over the text (`mg_mdl::lint`, made here):
unknown keywords, list counts that do not match, indices out of range,
parents that do not exist, keywords nwnmdlcomp would drop. They are marked
in the text and listed in the log.

Selection follows both ways: the cursor in a node's block selects the node in
the view and outliner; picking a node in the view moves the editor there.
Saving writes the file (keeping its line ends); a file changed on disk while
it has no unsaved edits reloads by itself, otherwise the viewer asks.

Large files: egui's `TextEdit` lays out the whole text on each change (the
toolset measured ~10 ms per keystroke at 14,000 lines). Decompiled creature
models run 10,000–25,000 lines and `a_ba` 126,000, so the editor is a
virtualized widget (only visible lines laid out, a line-indexed buffer), with
`TextEdit` kept only if the Phase 3 spike shows it fast enough.

### 4.8 Headless operation and galleries

`mgv` (the command-line tool) uses the same crates as the window:

- `mgv render MODEL|FILE [--anim A --time T] [--camera …] [--rig …] -o out.png`
- `mgv turntable MODEL --frames N -o DIR` (PNG frames; animated PNG)
- `mgv gallery SELECTION -o DIR`: SELECTION is a resource-name pattern, a
  2DA (`placeables.2da`, `appearance.2da`, `visualeffects.2da`), a hak or
  module, or a folder; writes thumbnails, `index.html` and `manifest.json`
  (name, layer, classification, nodes, meshes, animations, textures, bounds).
  Parsing runs in parallel; rendering uses one device. Re-running skips
  images whose inputs have not changed.
- `mgv decompile|compile FILE… [--backend …] [-o DIR]`
- `mgv info MODEL` (JSON), `mgv texture IN -o out.png`, `mgv which|ls` for the
  resource stack.

Headless rendering needs a GPU adapter but no display (Vulkan, Metal, DX12,
or GL as a fallback).

### 4.9 The window

A 3D view in the middle, the resource browser and outliner on the left, the
inspector on the right, the animation timeline and log at the bottom, and the
ASCII editor as a tab beside the view (docked with `egui_dock`, so it can sit
side by side). The camera orbits, pans and zooms as in the toolset's model
viewer, with framing, front/side/top views and a fly mode. Views are taken
from the model's front: creatures face +Y, but the game's placeables face
−Y (armoires' doors, chairs' and thrones' seats, a standing mirror's glass;
checked on 16 common placeables), though Neverblender's notes say all
models face +Y, and use points do not tell (a standing mirror's is behind
its glass). Tiles and effects keep +Y. `--yaw` stays absolute. Open by
File › Open, drag and drop, the command line, or the browser.

## 5. Phases

Each phase ends with a demonstrable result and green tests.

### Phase 0: Bootstrap
Workspace on the toolset's crates (git, pinned), lint and format settings as
the toolset's, CI on three systems, the plan and `CLAUDE.md`.

### Phase 1: Headless core
`mgv-library` (install, layers, the opened file's folder, model cache),
`mgv-stage` (actors, animation player, particles, dangly meshes, model lights,
the studio rig, the camera, framing), offscreen rendering; `mgv render`,
`mgv info`.
**Exit:** every model in the game loads into a stage and steps a second of
its idle animation without error; renders of reference models match golden
images.

### Phase 2: The application
eframe shell with docked panels, the 3D view (orbit, pan, zoom, framing,
views), opening files and game resources, the resource browser, outliner,
inspector, animation timeline, screenshots, settings kept between runs.
**Exit:** `egui_kittest` flows: open a model from disk and from the game,
play an animation, select a node.

### Phase 3: Model tools and the ASCII editor
The native decompiler, the nwnmdlcomp and engine back ends, one-click
Decompile, Compile and Compile & reload; the editor with highlighting,
diagnostics, outline and selection sync, hot reload on edit and on file
change.
**Exit:** every binary model in the game decompiles natively, and the ASCII
reads back to the same model; nwnmdlcomp compiles the native ASCII of a
sample; an edit in the editor shows in the view within one reload.

### Phase 4: Every visual file type
Textures (mip levels, channels, alpha, TXI), PLT colouring, MTR, walkmeshes
alone and over their models, blueprints, 2DA rows (creatures by appearance
with phenotype, parts and colours), tilesets, GUI models; haks, modules and
folders as sources.
**Exit:** every texture, walkmesh and tileset in the game opens; previews of
every blueprint type.

### Phase 5: Lighting, overlays and debug views
Lighting rigs (studio, area from `environment.2da`, custom), tile lights,
fog, skyboxes; the overlay renderer, picking, debug views.
**Exit:** an area-rig render of a tile matches the toolset's area view of the
same tile and light; picking selects every node type.

### Phase 6: Emitters and visual effects
The emitter inspector (live parameters), restart and burst; the
`visualeffects.2da` browser applying effects to a target with
impact/duration/cessation; progfx beams and node attachments.
**Exit:** every `visualeffects.2da` row with a model applies to a stand-in
creature without error; a sample matches client screenshots of the same
effect.

### Phase 7: Batch rendering and galleries
`mgv gallery`, turntables, incremental re-runs, the HTML index.
**Exit:** a gallery of every placeable in `placeables.2da` within the
performance budget; identical bytes on a second run.

### Phase 8: Hardening and release
Packaging (§7), the user manual (in the app under Help), crash reports,
performance budgets in CI, releases built by CI.

### Phase 9: Native compiler
ASCII to binary in process, on every platform, keeping EE features where the
binary format holds them; checked against nwnmdlcomp's output, the engine
compiler's, and in the game. Scoped on 2026-10-07; stages A (the writer,
`binary.rs`), B and C (`compile.rs`) and D (the default) are
done, each checked in the game. The code was written in `mgv-mdl` and
moved to the toolset's `mg-mdl` on 2026-10-09 (`mg_mdl::binary_write`,
`compile`, `ascii_write`; §10.1); what follows names the files as they
were here.

**Stage A so far.** All 25,597 compiled models in the game, read, written
and read again, are the same `Model`, and nwnmdlcomp decompiles a sample of
the written files (skins, dangly and animated meshes, emitters, walkmeshes
among them) as it does the originals. What the writer derives was set
against the bytes BioWare's compiler and nwnmdlcomp wrote: face normals and
plane distances agree in 99.9% of 8 million faces, the faces beside each in
99.3%, mesh boxes in 99.6%, radii and averages in 94%. Three things that
measuring showed:

- A mesh's box holds its origin as well as its vertices, and its average
  counts a place once however many corners meet there.
- Part numbers are the nodes' order in the *file* the compiler read, which
  a compiled model's tree does not keep: in 4,343 of 22,787 models without
  a supermodel they are a permutation of the tree's order. A node the
  supermodel has at the same place by name takes its number; one it lacks
  there has −1; what is under such a node keeps its own. So a supermodel's
  numbers are read from its compiled file (`PartNumbers::read`), not
  derived.
- The game ignores the function pointers: its own compiler leaves run-time
  values there, in files the game ships.

**In the client** (`mgv-mdl/tests/client.rs`, by hand on the toolset's
off-screen display: a scratch module, the toolset's client sandbox, a
screenshot of its window). An armoire, a wererat, a sitting man and a red
dragon, with their supermodels, eight models in all: written again and put
in the scratch user folder's `development`, the game draws the scene as it
does with its own files (the pictures differ by 0.05 a channel, as two runs
of the originals do). Stage A is done.

The same test answered the open question. **The game finds a supermodel's
animations for a model's nodes by part number, not by name**: with `a_ba`
and its supermodels written again under numbers a compiler would give them
afresh, the man no longer sits as he did. So:

- A model compiled again must keep the part numbers its compiled version
  has, wherever other models are compiled against it. The native compiler
  will take them from the compiled model of the same name it finds (a
  node of the same name at the same place keeps its number; new nodes get
  numbers past the old count), and only number from scratch a model that
  is new.
- Through ASCII, a compiler numbers nodes in the order of the text. So the
  decompiler writes a compiled model's nodes in the order of their part
  numbers (`write::file_order`; a parent still before its children), as
  nwnmdlcomp's does for a model without a supermodel: of 24,298 such
  models in the game, 5,079 are numbered in another order than their
  trees', and all keep their numbers through the text; nwnmdlcomp compiles
  it back to the numbers they had. Kept in the tree's order instead: a
  model with two nodes of one name (text tells them apart only by a child
  following its parent), and one whose skin would be written before a bone
  of its own (nwnmdlcomp knows only the nodes it has read by then).
- With a supermodel of its own (`a_ba` has one) no text keeps the numbers:
  BioWare's have gaps there. That is for the native compiler's rule above.

**Stage B** (`mgv-mdl/src/compile.rs`; `mgv compile --with native`, and
Model › Compile with › Moonglow in the window; not Automatic's choice yet).
`mg-mdl`'s ASCII reader already makes of a text what a compiled model holds
(a vertex per corner, normals from smoothing groups), so the compiler adds
little: tangents for a render hint given without, a walkmesh's tree where
the text has none, a shininess of 1 where the text does not say, animated
sets spread over the render vertices, controllers a node's type does not
have left out with a note, and the part numbers: by the order of the text,
from the supermodel, and from the compiled model of the same name where
there is one.

- All 24,874 compiled models in the game without skin meshes or two nodes
  of one name, decompiled and compiled again, are the models they were,
  with the part numbers and node counts they had; the 24,298 whose
  numbers are their own get them back from the text alone.
- Against the game's own compiler on the same text: the five models of
  the engine test read back the same from both, and for a cube that
  leaves normals and tangents to the compiler, both give the same 24
  vertices, with normals and tangents equal to four decimals (so the
  game's normals are area-weighted, as the reader's are, and its tangents
  the usual ones).
- In the client: the scene's six models without skins, compiled from
  their decompiled text, `a_ba` and its supermodels among them, are drawn
  as the originals, the man sitting on them as before.
- A model compiles in about a tenth of a second, against a second and a
  half through the game.

**Stage C** (skins). A text's skin names its bones per vertex, which the
ASCII reader already resolves; what a compiled skin holds besides is where
each node of the model sees the skin from at rest (a rotation and a
translation a node, `compile::inverse_binds`), and the bone tables the
writer makes. More than 18 bones are written in EE's larger structure.

- All 355 compiled models with skins in the game compile back from their
  decompiled text to the models they were (weights by bone, numbers), so
  all 25,227 models without two nodes of one name do.
- The inverse binds made from the model at rest are those of the files
  for 4,514 of 4,594 bones. The rest are one family, ten `c_wingdrg2_*`
  wing models, bound in another pose than they rest in, which no text
  holds.
- In the client: the red dragon and its supermodel compiled natively are
  drawn as the originals; and Neverblender's test mannequin, 52 bones a
  skin, lying posed where the wererat lay, is drawn the same compiled
  natively as from its text (which the game reads itself). So EE's
  64-bone structure, as the writer lays it out, is what the game takes.
- Dangly meshes, animated meshes and walkmeshes came with stage B: the
  reader had them whole.

**Stage D** (the default). `mgv compile` and the window's Compile use the
native compiler unless another is chosen (`--with engine`, `--with
nwnmdlcomp`; Model › Compile with); `auto` still reads, and means it.

- The game's own 7,235 ASCII models (a fifth of its models are text) all
  compile, in 3 seconds on this machine's cores, each to the model its text
  reads as.
- Neverblender's compile tool takes it as its default, and its end-to-end
  run passes on it: placeables, a skinned column, an FBX chest, two
  mannequins and a wolf, with no game started to compile and no
  nwnmdlcomp.

Left for later, on purpose: the game's compiler and nwnmdlcomp stay as
back ends (they are the oracles the tests compare with); the writer and
the compiler stayed in `mgv-mdl` until the toolset took them (§10.1).

**Why now.** It is the last thing that keeps nwnmdlcomp in use: the game's
own compiler cannot compile skin meshes, so every creature goes through a
32-bit program from 2018 that is built from source on Linux, does not run on
current macOS, allows 17 bones a skin (EE: 64) and drops normals, tangents,
`materialname` and `renderhint`. Neverblender, which is being made
cross-platform, depends on it for creatures.

**What there is to build on.**

- `mg-mdl` reads the binary format completely (`binary.rs`, about 730
  lines; the layout from nwnmdlcomp's headers, checked on all 25,597
  compiled models in the game) and reads ASCII into the same `Model`.
- The native decompiler writes that `Model` as ASCII, and every compiled
  model in the game reads back the same through it.
- Three oracles are already wired into the tests: nwnmdlcomp, the game's
  compiler, and the game client in its sandbox.

**What is missing** is the other direction, in two parts.

1. *A binary writer*: a `Model` laid out as the 32-bit memory dump the game
   loads. Headers, the name table, nodes with their type headers
   (mesh, skin, dangly, animmesh, aabb, light, emitter, reference),
   controller keys and data (Bézier keys included), animations with their
   node trees and events, and the raw data section with its offsets.
2. *What a compiler derives* that ASCII does not hold and a binary must:
   - vertices split or merged from `verts`, `tverts` and `faces` into
     per-vertex arrays, and the index list that is drawn;
   - vertex normals from smoothing groups, and tangents where a
     `renderhint` asks for them;
   - per-face normals, plane distances and adjacent faces (shadows), each
     mesh's bounds, average and radius, and the model's;
   - a walkmesh's AABB tree;
   - a skin's bone table, its four weights a vertex, and each bone's
     inverse bind rotation and translation;
   - dangly constraints and animmesh sample data;
   - node numbers, which must agree with the supermodel's for its
     animations to apply, so the supermodel is read first.

**Open questions**, each to be answered by measurement before the stage
that needs it:

- None left of those the scope listed: the game's normals and tangents are
  the reader's (stage B), 52 bones a skin work in the layout written
  (stage C; 64 is the documented limit, untried).

**Stages**, each ending with a result that can be shown:

| Stage | What | Shown by |
| --- | --- | --- |
| A | The binary writer, fed with models read from binaries | Every compiled model in the game, read, written and read again, is the same `Model`; a sample of the written files loads in the client and draws as the original |
| B | Derivations for meshes without bones; lights, emitters, references, animations | Decompiled game models compiled natively read back as the originals; the same ASCII through the game's compiler reads back the same (the differential the tests already make with nwnmdlcomp) |
| C | Skins, dangly meshes, animmeshes, walkmeshes | Creatures compiled natively and by nwnmdlcomp read back alike; a creature with more than 17 bones a skin animates in the client; Neverblender's end-to-end run passes without nwnmdlcomp |
| D | `mgv compile --with native`, then the default; the window's Compile; the manual | The corpus compiles in a time worth stating; nwnmdlcomp and the game's compiler stay as choices |

A is about the size of the reader. B and C are each larger than A, and C
carries the most uncertainty (skins are where nwnmdlcomp and the game are
least documented).

**Where it lives.** In `mgv-mdl`, beside the ASCII writer, on `mg-mdl`'s
`Model`: the viewer's side of the line (§10). It belongs in `mg-mdl` in the
end, where the toolset could use it too; it moved there on 2026-10-09
(§10.1).

**What it is not.** Not a re-implementation of nwnmdlcomp's output byte for
byte: the measure is the game (the model loads, draws and animates the
same), and reading back to the same `Model`.

## 6. Testing

| Tier | What | Runs |
| --- | --- | --- |
| L0 unit | Per crate; the ASCII writer and diagnostics on authored snippets; truncation tests | Always |
| L1 corpus | Every model in the install loads into a stage; every binary decompiles and reads back the same; every texture decodes | When a game install is found |
| L2 differential | nwnmdlcomp compiles native ASCII, and its decompile of that reads back the same; native ASCII equals nwnmdlcomp's ASCII after parsing | When nwnmdlcomp is found |
| L3 engine | The engine compiler compiles native ASCII; compiled models load in a sandboxed client | Linux, when the game is installed |
| L5 image | Offscreen renders against golden images; client screenshots for lighting and effects | GPU runners / locally |
| L6 UI | `egui_kittest` flows | Always |

Budgets (from the first measurements, only tightened): open the largest
binary model, reload `a_ba` from an edit, render a 1024² still, gallery
throughput.

Tests that open a GPU device call `mg_testkit::gpu::hold()` first (one device
at a time; many at once coincided with a kernel panic on the development
machine). Galleries use one device and render in sequence.

## 7. Packaging and release

The toolset's packaging, adapted: an AppImage and a Flatpak for Linux, an Inno
Setup installer for Windows (per-user by default), a universal macOS app in a
disk image; licence notices for third-party crates; a release workflow that
builds the three CI packages on a tag and drafts the release. App ID
`io.github.moonglow_toolset.MoonglowViewer` (macOS:
`io.github.moonglow-toolset.MoonglowViewer`); binaries `moonglow-viewer` and
`mgv`; `.mdl` registered as a model type. The Flatpak's source generator
learns git sources (the toolset's crates).

## 8. Licensing

GPL-3.0-only, as the toolset (whose crates it builds on). nwnmdlcomp is
BSD-licensed (Torlack / OpenKnights `_NwnLib`), so it could be bundled; the
viewer finds it instead, since it only builds as a 32-bit program and cannot
run on current macOS. Beamdog's shaders and all game assets are read from the
user's install and never redistributed.

## 9. Risks

| Risk | Mitigation |
| --- | --- |
| Editor speed on 20,000–126,000-line files | Virtualized editor widget (§4.7); a Phase 3 spike measures `TextEdit` first |
| Native decompiler misses something nwnmdlcomp writes | Corpus round trips through both readers, differential tests against nwnmdlcomp |
| The engine compiler needs a display, and fails on skin meshes | gamescope headless on Linux; nwnmdlcomp for skins; clear messages |
| Particle details differ from the game (mid values, bounce, wind, splat are not simulated) | Client comparisons per emitter type; fixes proposed upstream (§10) |
| The toolset changes its APIs | Pinned commit; the pin moves deliberately, with the test suite |

## 10. Toolset changes

Changes that belong in the toolset's crates are proposed here and landed
there when its owner says so. The first set landed on 2026-10-01 (toolset
`32fa513`), each settled where it could be against the game: probe models
compiled by `nwmain compilemodel` and particles measured in the sandboxed
client (the toolset's `notes_models.md` B.8, B.20, B.20a).

| Crate | Change | Viewer use |
| --- | --- | --- |
| `mg-render` | The depth buffer kept after a frame (`DEPTH_FORMAT`) | Overlays tested against the scene (§4.5) |
| `mg-render` | Normal maps on a model's own tangents (the stock shaders' frame), else screen-space derivatives | Drawn as the game draws them |
| `mg-render` | Particles: `bounce` (measured: 0.8 of the speed kept, × `bounce_co` off the ground) and `m_isTinted` (the light at the emitter; the area's part matches the client exactly); gravity confirmed (mass × 9.8) | Effects and creatures |
| `mg-render` | Animations played once hold their last frame; `anim::locals`, `compose` and `blend` for transitions | Players hold at the length; transitions over the new animation's `transtime` |
| `mg-mdl` | Source maps (`ascii::read_mapped`): each node's and animation's lines, notes on what the reader skipped | Cursor and selection sync by node index |
| `mg-mdl` | What the game's compiler writes, read back: `materialname` (texture3 slot), `renderhint` (+0xE4), tangents, Bézier keys (value and two handles), the emitters' three-stop IDs (448–472, not nwnmdlcomp's) | Lossless decompile |
| `mg-mdl` | ASCII integers as C reads them (`spawntype -1` is 0xFFFFFFFF, as compiled) | The decompiler writes −1; the nwnmdlcomp back end gives that compiler 0 |
| `mg-mdl` | Walkmesh files (`walkmesh::Walkmesh`): nodes under the object's root, surfaces per door state, use and door points | Walkmeshes alone and on their models |
| `mg-resman` | Layers changed in place (`ResMan::rescan`, `replace`) | Rescans and editor buffers keep each layer's place |
| `mg-preview` | Creatures by appearance alone (`CreatureLook`, `creature_look`) | Creature browsing (the right foot, which the viewer's own blueprint fields missed) |

Landed since, in v0.7.0: a coloured texture name takes
the PLT before a TGA or DDS of the name (`mg-render`, toolset `bdd5818`;
the game colours a dwarf's head, a PLT and a plain gray TGA, with the
creature's skin), and a body part whose mesh names a texture that does not
exist takes the one of the part model's own name (`mg-preview`, toolset
`8b7e31f`; `pfh0_belt063` names `beltmerged`). The viewer's wrappers for
both are gone; `mgv_stage::textures::part_fallbacks` stays for a part
model opened on its own, which is no preview.

The viewer's pin was v1.16.1 on 2026-10-07 (it is v1.20.5 since
2026-10-09, §10.1), and with it came the toolset's
renderer as of that release, with nothing to adapt but the scene's clock
(`Scene::time`, the stage's elapsed time, for the water's ripples):
vertex colours and a second UV set for the community tileset shaders
`vertexalpha` and `mzlm`, drawn by the toolset's own shader when a
material names them; see-through meshes drawn in two parts; water (TXI
`proceduretype arturo` and `bumpmaptexture shinywater`, approximated);
linked particles; a static placeable with no visual transform and a TGA's
right-to-left bit ignored, both measured in the client. The window
follows the toolset's forms: field labels in the strong colour, section
headings in Ubuntu Bold over a rule, palette swatches for PLT colours
(`mgv-ui/src/widgets.rs` and `palette.rs`, copies of the toolset's, which
its interface crate does not export).

Not taken, because the game does not do them: UV sets 2 and 3 (no
shader reads them; the toolset has since taken vertex colours and UV set
1, for the community shaders above); the emitters' three-stop
values (`colorMid`, `alphaMid`, `sizeMid`, `percentStart/Mid/End`: the
client draws start to end whatever they hold); anything for `twosidedtex`
(one-sided aligned particles show from both sides). Not measured, so not
simulated: wind on particles, `splat`, `deadspace`, and the point lights'
exact share of a tinted particle's light (within 20/255 in the one scene
measured).

### 10.1 Proposed on 2026-10-07

Offered to the toolset after Phase 9, at viewer 0.1.6 (`f76dd4a`).

**Taken up on 2026-10-09** (toolset `eac4a96`, in its v1.20.5; the
viewer's pin is v1.20.5 since the same day):

- The code is `mg-mdl`'s: `mg_mdl::binary_write`, `compile`,
  `ascii_write`, `lint`, `outline`, `keywords` and `mg_mdl::decompile`,
  the same sources but for their paths. The viewer's copies are gone;
  `mgv-mdl` keeps `tools.rs`, the external back ends. The tests on the
  game's models went with the code (the toolset's `mdl_compile.rs`,
  `mdl_decompile.rs`, `mdl_lint.rs`); the three that need nwnmdlcomp, the
  game's compiler or the client stay here (`mgv-mdl/tests/nwnmdlcomp.rs`,
  `engine.rs`, `client.rs`) and are the check of the toolset's compiler
  against the game.
- The toolset uses it: `mg verify` reads models kept as text, `mg cat
  --text` and Save As Text write a compiled model as text, `mg pack
  --compile-models` and the hak editor compile.
- The reader keeps each node's part number (`Node::part`), and
  `mg-render` binds compiled models and animations by it (by name where
  either is from text), which the viewer has with the pin. By the
  toolset's count 70 of the game's models have nodes the two ways move
  differently.
- With the pin came the renderer's other changes since 1.16.1: a cut-out
  texture cut at alpha 0.2, an MTR's `twosided`, a particle flip-book
  from the picture's top left, a Linked ribbon's width, points nearer
  than the near plane not projected.

Not taken up: the other findings wait to be confirmed there before its
notes change; the window widgets are not exported and the tight camera is
not `mg-preview`'s, so `mgv-ui/src/widgets.rs`, `palette.rs` and
`OrbitCamera::frame_tight` stay the viewer's. What was proposed, as it
was written:

**Code that could move to `mg-mdl`** (GPL-3.0 like the toolset, built only
on `mg-mdl`'s public types, no dependency the toolset lacks):

| Viewer file | What it is | Why the toolset would want it |
| --- | --- | --- |
| `mgv-mdl/src/binary.rs` | The binary writer: `write(&Model, &PartNumbers)`, every node type, skins in the 17-bone and EE's 64-bone structure; `PartNumbers::read`, `part_numbers`, `number_nodes` | `mg-mdl` reads compiled models and cannot write one |
| `mgv-mdl/src/compile.rs` | The compiler: `compile(text, &Sources)` and `compile_named(text, name, lookup, compiled_before)`; what a text leaves to a compiler (tangents, a walkmesh's tree, shininess 1, inverse binds, part numbers), notes by line on what it left out | `mg pack`, `mg verify` and the hak tools could compile ASCII models with no game and no nwnmdlcomp, on all three systems |
| `mgv-mdl/src/write.rs` (with `outline.rs`, `keywords.rs`) | The ASCII writer (lossless decompile): `to_ascii`, `to_ascii_in_order`, `file_order` | `mg` prints most resources as text, models not |
| `mgv-mdl/src/lint.rs` | Diagnostics on an ASCII model by line (`lint`, `check`, `check_p2p`) | `mg verify` checks a module's models for missing textures, not for what the game would refuse or misread in their text |

Their tests would move with them (`mgv-mdl/tests/compile.rs`,
`decompile.rs`, `nwnmdlcomp.rs`, and the two run by hand, `engine.rs` and
`client.rs`, which already use the toolset's client sandbox): all 25,597
compiled models round-trip, 25,227 compile back from their decompiled
text, the game's 7,235 ASCII models compile. One addition to the reader
would replace `PartNumbers::read`, which reads the bytes a second time: a
node's part number and the header's node count on `mg_mdl::Model`.

**What the game showed, against the toolset's notes** (`notes_models.md`):

| Where | The notes say | Measured |
| --- | --- | --- |
| B.19, binding | Unknown; "Moonglow should bind by name" | **By part number.** `a_ba` and its supermodels written with fresh numbers: the man no longer sits as he did (`client.rs`, 2026-10-07) |
| B.19, part numbers | File order, from nwnmdlcomp's source | Confirmed, and a compiled tree does not keep that order: 5,079 of 24,298 models without a supermodel are numbered in another order than their trees'. A node the supermodel lacks at the same place has −1 where its parent matched |
| B.4, B.7, function pointers | "Ignore"; garbage in EE | Confirmed in the client: files written with zeros there are drawn as the originals; the game's own compiler leaves run-time values in files the game ships |
| B.9, mesh bounds | The fields, not how they are made | The box holds the origin as well as the vertices; the average counts a position once (boxes of 99.6% of the game's meshes, radii and averages of 94%) |
| B.9, shininess | (not said) | 1 where a text does not say (the game's compiler) |
| B.11, skins | EE's 0x3B0 structure "probably `i16[64]` plus 128 more bytes", unverified | A skin of 52 bones written so (bone node numbers as `i16[64]` at 0x2B0, zeros after) is drawn posed by the client as from its text; 64 itself is untried |
| A, normals and tangents | (not said) | The game's compiler's are the reader's, to four decimals: area-weighted normals, the usual tangents |

**What follows for `mg-render`.** `anim.rs` binds a supermodel's
animations to a model's nodes by name. The game goes by number, so the
two differ wherever a model's numbers and names disagree with its
supermodel's: a node renamed but numbered alike moves in the game and
not in the toolset; a node of a supermodel's name at another place in the
tree (number −1 or its own) the other way round. How many stock models
that touches is not counted. The viewer draws through `mg-render`, so it
has the same difference.

**Smaller things.**

- `mg-ui`'s form widgets and palette chooser exported (field labels,
  section headings, the palette swatches): the viewer holds copies
  (`mgv-ui/src/widgets.rs`, `palette.rs`) that have to follow each change
  of style by hand.
- A camera framed on the posed vertices as the picture's shape sees them
  (`mgv_stage::OrbitCamera::frame_tight`, `Stage::bounds`): `mg-preview`'s
  thumbnails would fill their frame for long or tall models (dragons).
- Ten `c_wingdrg2_*` wing skins are bound in another pose than they rest
  in, which no text holds: compiled from text, their inverse binds come
  from the rest pose (right for 4,514 of the game's 4,594 bones). Worth a
  line in B.11.

### 10.2 Moonglow Toolset 2.0 (2026-10-21)

The pin is v2.0.0, the toolset's milestone M6 of its shader plan (the
toolset's `docs/shaders-proposal.md`): `mg-render` draws with the game's
own GLSL shaders, compiled on the user's machine by `mg-shader` (glslang,
its C++ built with `cc`; naga 30) from the install, the haks' replacements
of stock includes and the custom shaders MTRs name. The viewer takes it
as the toolset does:

- **On by default, with a switch.** `mgv_stage::GAME_SHADERS_BY_DEFAULT`;
  the window's **Shaders** (toolbar, View › Game shaders; kept as
  `Settings::game_shaders`, `None` following the default) and `mgv`'s
  `--no-game-shaders` (render, turntable, gallery, sheet; `Shot::game_shaders`,
  part of a gallery's input hash).
- **Compiled where they are drawn.** The window compiles them while the
  frames go on (`Renderer::game_background`, a frame asked for when one is
  ready, and again at 30 a second while a program that reads the clock is
  drawn and the scene plays); a picture waits for them, so headless output
  stays the same for the same input. Both keep compiled programs in the
  viewer's cache folder (`mgv_stage::shader_cache_dir`), set by the two
  programs, not by tests.
- **Failures fall back and are said.** A program that does not compile is
  drawn with Moonglow's shader: the log says which and why once, `mgv` on
  standard error.
- **What changed besides:** the scene's `environment` (no area: the
  defaults, noon of a new module's day); nwnmdlcomp's decompile back end
  writes self-illumination in both spellings, since the toolset's reader
  (1.34.4) no longer reads nwnmdlcomp's `setfillumcolor`, which the game
  ignores and nwnmdlcomp alone compiles.

Checked (2026-10-21): every mesh of a placeable, a dragon and a
part-based guard is drawn by the game's programs, within a level on
average of Moonglow's port (`the_game_s_programs_draw_its_models`); an
authored program pair in a folder draws and sways
(`a_material_s_own_shaders_draw_it_from_a_folder`); the window's switch
(`the_game_s_shaders_draw_the_view_and_switch_off`). By eye, against 0.1.8:
The Domains of Dread's swaying trees move with the clock, and its
`tdod_shaders` lighting include lightens what it lights, as in the game.

The pin is v2.8.0 since 2026-10-27 (asked for by the toolset's session).
Nothing in the viewer needed changing: it builds and its tests pass
unchanged, the game's compiler and client tests included, and pictures
match 0.2.0's (within 0.02 of a level on average for The Domains of
Dread's swaying tree, the same elsewhere). Its renderer changes since 2.0
(measured in the client there: cut-outs solid in the picture, upright
particles turned to the eye, a placeable's default reflection `chrome1`,
custom shaders reading `tverts2` and `tverts3`, tangents only with a
render hint) come with the pin.

The pin is v3.4.0 since 2026-11-02. The renderer's new fields are the
shadows (`Scene::shadows`, `light_shadows`; `PointLight::casts_shadows`,
`shadow_lift`) and line shapes (`Scene::line_shapes`): the viewer draws
no shadows, as the toolset's pictures and thumbnails draw none (its model
viewer alone lays a shadow-only ground under the model, a switch the
viewer took after the release: the window's **Shadow**, below). Nothing else needed changing; the tests pass, the
game's compiler and client tests included. Pictures against 0.2.1: the
same for models, tiles, items and creatures; what changed is the
toolset's, each read from the client there: an additive mesh added by its
alpha (the globe of invulnerability, `vdr_globemax`, faint where it was
bright), particles drawn as motion-blurred streaks (`vim_magknock`).
Others that come with the pin: soft particles in Moonglow's own particle
shader, a see-through cut-out lit through, tangents split at mirrored
seams, an animation through a chain of scaled supermodels at each link's
scale. And the viewer now draws through the targets' framebuffer copies
(`Renderer::render_targets`, as the toolset's views do, in place of
`render`): shiny water is the game's `fswater` with what lies under it
(the toolset's `GAME_WATER`, read closer to the client than Moonglow's
own water: `ttr01_b20_01` lighter and reflecting), and particles are soft
where they meet what is behind them.

**The Shadow switch** (2026-11-02, as the toolset's model viewer has it,
its commit `a0679bd1`): with it on (the default; `Settings::model_shadows`,
the toolbar and View › Shadow), the stage lays a ground under what is
shown (`Stage::shadow`, `stage::ground`): a square at the foot of its box
where it stood at its first step after it changed, a centimetre below,
`max(size) × 1.5 + 0.5` m to each side, unlit and of the background's
colour (made again when the background changes), receiving the area
light's shadow at 0.6 (`GROUND_SHADOW_OPACITY`; fading as far up the
picture as the fog reaches, else all the way). Pictures (`mgv`, galleries,
sheets) leave it off. `the_shadow_falls_on_an_unseen_ground` holds that it
only darkens; `the_shadow_switch`, the window's switch. The 3D view's
toolbar wraps onto a second line where the view is narrow.

The pin is v3.14.0 since 2026-11-07, with nothing to change: the
linter takes the decompiler's `setfillumcolor` and `selfillumcolor` pair
as it is (reported from here), `Billboard_to_Local_Z` particles lie flat
in the emitter's plane, a robe's `HIDEHEAD` leaves the head on, a custom
skeleton's body is drawn as the game draws it.

### 10.3 Clips of visual effects (2026-11-07)

Asked for by The Domains of Dread through the toolset's session: its
300 to 400 spell and ability effects reviewed in a web gallery, each a
clip from one camera (a sequence of `render --time` stills is framed
anew each time, so the model shrinks as the effect grows). `mgv clip`
(`headless::clip_points`, `headless::clip`): the stage is set up twice
alike; the first steps through the clip and gathers where everything is
(`Framing::Clip`: the meshes, and each particle that shows, its alpha at
least 0.05 and an added one's colour too, by its quad shrunk to half about
its middle, since a particle's texture fades towards its edges: a
fireball's smoke reaches 4 m at its corners; `Framing::Model`: the
model's meshes alone), the second is drawn from the one camera fitted to
all of it. `--json` gives each effect's facts for the page (loops or
plays once, its animations' lengths, its sounds and `progfx` rows).

With it, two things the game does that the stage did not:

- **An instant effect plays once and is gone** (`Actor::vanishes`): an
  effect of any type but `D` plays its sequence once and disappears, as
  the game removes it; before, its last animation looped (the green
  vision impact started over after its 1.7 s).
- **A creature blueprint's effects take its size** (`Shown::size`, from
  `Appearance_Type`): ground effects had a medium creature's model
  whatever the blueprint.

Not done: a projectile flying from the model to a point, and beams
between two (the rows' `P` and `B`, and `progfx` types 7, 10 and 11, are
the engine's own drawing).


### 10.4 A worn part's own materials (2026-11-16)

Reported by The Domains of Dread: its Vistana man (head 253) wore a cap
drawn half in the head's PLT, the eyebrow on the cap, though the head
drawn alone showed the cap whole. `mg-preview`'s `plt_fallbacks`
(`creature.rs`) gives a worn part's mesh the part's own texture whenever
the mesh names one shaped like a part's (`p<g><r><pheno>_<rest>`); the
cap names `pmh0_head253c`, its own TGA and MTR, which TDoD's `heads.py`
gives every material of a head. The renderer applies the replacement
after reading the MTR, so the cap's `texture0` became the PLT too.

The game keeps such a mesh's own: nwn.wiki (PLT) says an MTR named as a
part mesh's bitmap overrides the PLT, and the client drew TDoD's head 253
with its cap (two pictures, October 2026). The change for the toolset: in
`plt_fallbacks`, keep a bitmap that names no PLT and resolves to an MTR, a
DDS or a TGA. The viewer's workaround until then,
`mgv_stage::textures::worn_renames`, drops those replacements from a
preview's parts (held by `a_worn_parts_meshes_keep_their_own_materials`).
No base-game part names such a texture (the game has 7 MTRs, none a
part's): 80 of its creature blueprints render byte for byte as before.

Not known: whether the game keeps a part-shaped plain TGA or DDS that has
no MTR (the workaround keeps it, as the 1.87.8193.35 fix "textures on
body parts that don't use PLT" suggests); the client was not run for it.

### 10.5 Moonglow Toolset 5.3.0 (2026-11-25)

The pin moved from v3.14.0 to v5.3.0 with nothing to change in the
viewer: it builds, and its suite passes without a GPU (the GPU suites,
`mgv-stage`'s, `mgv-gallery`'s and `mgv-ui`'s, wait for the
toolset's machine locks). The unused `mg-erf` workspace dependency is
gone. `mg_testkit::gpu` is now `mg-testkit-gpu`'s, re-exported, and
lets four tests hold the GPU at once unless `MG_TEST_GPUS` says
otherwise; the viewer's GPU suites run with `MG_TEST_GPUS=1`, one device
at a time as §6 says. The worn-parts workaround of §10.4 stays.

### 10.6 The 5.x look (M6 part A, 2026-11-25)

The viewer takes the toolset's shared look from `mg-uikit` (same tag,
without its `dock` feature, which is part B's choice): `mg_uikit::apply`
each frame with `Settings::theme` (Dark until View › Theme says Light;
kept between runs, a settings file without it loads as Dark), its fonts,
`form::field_label` and `section_heading` in place of the copied
`widgets.rs` and its Ubuntu Bold file (the kit has no `next_section`, only
its `SECTION_GAP`: a three-line helper stays in `panels.rs`). The
ASCII editor's colors are the `mdl-*` tokens (their dark values are the
colors it had), its ground `inset`, its selection `code-select`, its
diagnostics `error`, `warn` and `info`; the 3D view's selection is
`select`, the Timeline's event ticks `warn`. What is data stays as it is:
axes, grid, walkmesh and wireframe colors, node markers, PLT palettes,
textures, a light's color. The ruled renames (§9.17 of the toolset's
`docs/ui-redesign-proposal.md`) are made: Outliner, Timeline, and the View
menu's Grid, Axes, Model lights, Game shaders, Shadow, with the manual.
The dock layout is not stored (only `Settings` is), so no saved layout
names a tab. Not yet: the Top Bar, the docks, the 3D View header, the
editor header, the Status Bar and Gallery mode (parts B and C).

### 10.7 The 5.x shell (M6 part B, 2026-11-25)

The window is built from `mg-uikit`'s shell parts, its `dock` feature
on against stock egui_dock 0.21 (no patch: the toolset's vendored
additions serve floating editor windows, which the viewer has none of;
`allowed_in_windows` is false). `mgv-ui/src/shell.rs` composes them,
taking the toolset's `mg-ui` as its worked example but none of its
bookkeeping:

- **Top Bar** (`shell::top_bar`, the kit's `top_bar`, `vsep`,
  `menu_bar_style`, `menu_style`): the four menus, every item
  unchanged; Open and Save as icon buttons after them; Decompile, Compile
  and Compile and View at the right end, their words gone under 1300.
  Each is enabled by the predicate its menu item uses (`Viewer::can_save`;
  the others are always enabled, as their menu items are).
- **Docks** (`PanelHeader`, `DockTabs`, `FoldStrip`, `fold_button`,
  `Yields`): the editor area alone is a `DockArea` (3D View | Texture,
  ASCII; three groups from 2560, laid out at the first frame, by Reset
  Layout, and again where the window crosses 2560 while its groups are
  still the other default's). The panels stand where `shell::place` says: Left Dock
  Resources over Outliner; Right Dock Inspector over Lighting, tabbed at
  280 under 1400, two columns from 2560 (Inspector and Log | Lighting and
  Effects, `Yields::right_first_column`); Bottom Dock Timeline, Effects,
  Log (Timeline alone from 2560), open on the Timeline. `focus` routes a
  panel to its dock and a closed Texture or ASCII back beside the other.
  Each dock folds by its one control (the side docks' fold button, the
  Bottom Dock's Status Bar switch); the window crossing a fold width gives
  the user's fold up. (Part D, §10.9: panels now move between docks and
  the layout is kept between runs; Reset Layout clears both.)
- **Document tabs** (`dock::doc_tabs_style`, `doc_tab_title`,
  `doc_tab_marks`, `shell::doc_tab_parts`): kind icon, close button on
  the front and hovered tab (Texture, ASCII), the modified dot on ASCII
  (said "Modified") in place of the title's " *" (the window's title
  keeps it); the tab named by its title.
- **3D View header** (`header::EditorHeader`, `popover::Popover`,
  `paint_swatch_button`): Frame, the View menu; Grid, Axes, Overlays
  (Walkmesh, Wireframe, Normals, Nodes, Shadow casters), Shaders, Shadow,
  Model lights as icon toggles, the background swatch (egui's color
  picker hung from it). From 2560 the toggles carry their words and
  Overlays unfolds, gated on `Yields::wide`, as the toolset gates its
  area header.
- **ASCII editor**: its header (Save, Compile, Compile and View, the
  state text at the right: the file's name, its path in the tip, capped
  at 320 with a form for More); the
  diagnostics a resizable strip under the text, its `PanelHeader` title
  row with the error and warning counts as its badges, after the title.
- **Status Bar** (`status::bar_sized`, `StatusSwitch`, `StatusLog`,
  `Hints`, `StatusItem`, `StatusJob`): the Bottom Dock's switches, the
  Log's last line while it is out of sight, the hints of the panel under
  the pointer at the last frame (the 3D view's camera, as `view3d.rs`
  does it; Double-click Apply effect over Effects; Ctrl + Wheel Zoom
  texture over Texture), the document with its dot, its origin and the
  game folder (from 1400). The bar yields in Moonglow Toolset's order
  (`mg-ui`'s `shell::status_bar`, parity the rule): the Log's last line
  takes its room up to its cap before the hints get any (96 while the 3D
  View is the focused editor, its hints being many as an area's are; 160
  beside Texture and ASCII), the hints drop whole from the end, then the
  line is cut down to 48, then it goes (`shell::log_line_room`).
- **Effects** rows stay on one line, cut short with the whole name in the
  tip, so the wide layout's narrow second column does not wrap them.

Upstream needs (the viewer's workarounds in place):

- Stacked panels and columns: the kit has them since 5.4.0
  (`stack::StackLayout`, `stack_heights`, `stack_seams`,
  `column_seam`; gap closed in the kit), but the viewer keeps its own
  (§10.10): its docks hold panels in a fixed order by `shell::place`,
  stacked with a resizable `Panel::top` (the first 55% of its column, 90
  at least, a seam kept as the upper panel's height in points), where the
  kit's sections share the height equally, 80 at least, kept as shares.
- The document tab's close button: the kit's `shell::doc_tab_close`
  since 5.4.0, which the viewer uses (gap closed). The menu bar's
  last-frame width is still `mg-ui` code copied in.
- Badges in a `PanelHeader`: the kit's `PanelHeader::badge` since 5.4.0,
  which the viewer uses (gap closed): the diagnostics counts stand after
  the title, as the owner ruled ("Viewer badges: kit slot", §10.10).

Left at part B: Gallery mode (built in part C, §10.8); the Creature
section's two-column grid and swatch-combo color pickers, the Timeline's
one transport row over a full-width scrub bar, the texture's caption
line, panels dragged between docks and the layout kept between runs
(all built in part D, §10.9). Dock panels are not closed one by one (the
docks fold instead), as the toolset's are not. The
app opens at 1440 by 900, under the 1500 at which the Left Dock folds,
as the toolset opens at 1280 by 800 with its Left Dock folded: the
owner ruled to keep it ("Viewer width: keep", 2026-11-25). A size the
user gives the window is kept between runs.

### 10.8 Gallery mode (M6 part C, 2026-11-25)

The Resources panel's list as pictures (proposal section 9.17; the
boards "Resources as a Gallery" and "Gallery Tab at 3440×1440"), in
`mgv-ui/src/gallery.rs`, from `mg-uikit`'s gallery parts:

- **The switch**: List and Gallery icon buttons (`IconButton`,
  `Icon::List`, `Icon::Gallery`, as the toolset's palette has them)
  beside the count, the kit's `size_slider` (64 to 220) after them in
  Gallery mode, on a row of its own where fewer than 64 points are left.
  Both are kept in `Settings` (`resources_view`, `gallery_side`). The
  Left Dock opens 440 wide in Gallery mode (three pictures a row, the
  board's).
- **The grid**: the kit's `GalleryGrid` (cells that grow, only the rows
  in sight laid out and painted, one Tab stop, the keys by `step`) in a
  vertical scroll, `GalleryCell` for each: the name in Hack 11 on one
  line, the type as the detail line where the filter lists more than one
  (a creature's `row N`), the kind's icon (`Icon::Model`, `Creature`,
  `Placeable`, `Door`, `Item`, `Texture`, `Walkmesh`, `Shaders`,
  `File`), said by its file name. The Creatures filter has its gallery
  too (bare creatures by `appearance.2da` row, as `mgv gallery`'s
  `2da:appearance` pictures them). As in the list, a click shows (opens
  what is not shown already), the arrows step and show, and a
  double-click or Enter (the grid's `activated`) opens too; the Status
  Bar's hints over a gallery are the board's: Click Show, Up Down Row of
  pictures, Left Right One picture (the coordinator's ruling: the board
  and the list win over the brief's click that only chose).
- **Open as Tab**: `Icon::OpenInTab` in the Resources header opens the
  **Gallery** document tab (`Tab::Gallery`, closeable, also View ›
  Gallery) in a group of its own left of the 3D View's (the wide board),
  its header the filter, the search, the slider and the count; Resources
  goes back to its list. Opening from it focuses the 3D View in its own
  group, so the gallery stays in sight.
- **Pictures** (`gallery::Pictures`, after the toolset's `Thumbnails`;
  since 5.4.0 over the kit's `PaintedPictures`, §10.10):
  each frame the grids ask for the cells in sight and the row under them
  (`GridOutput::drawn`, `ahead`); after the frame those not made are
  made in order, at most 8 and for 4 ms (one in every frame), on the UI
  thread, by a `Painter` (a trait, so the lib tests use a GPU-free fake).
  The app's `ViewerPainter` draws models, blueprints, materials and
  creatures on a `Stage` and `Viewport` of its own on the **window's
  device** (`Gfx`'s `Gpu`, never a second one), 224 pixels square,
  with `headless::thumbnail_shot` (the command line's default shot: the
  same framing and light as `mgv gallery`) and the new
  `headless::still_unwaited`, which draws with the game's programs made
  in the background (`game_background`) and reads the picture back only
  once it is whole: one still waiting for a program is drawn again in a
  later frame (the painter's game waker asks for it, and the grid asks
  every 50 ms), and after 20 s of waiting taken as drawn; a picture
  scrolled out of sight stops waiting. `still` and `picture` wait as
  before (`a_picture_unwaited_is_the_still_once_whole` in the stage
  tests holds the two to the same bytes). Textures (TGA, DDS,
  PLT at palette row 0) are the texture itself: the smallest mip level
  still 224 a side, decoded and shrunk on the CPU, never uploaded whole.
  Walkmeshes, TXI and the rest show their kind's icon and are never asked
  for. A failure is kept as "No picture" with its reason in the cell's
  tip, and not tried again; so is a model picture with nothing drawn in
  it, every pixel the background ("nothing to draw": the base game's
  `a_ba_coat`, `a_ba2_coat`, `a_ba2_coat_cus` have only `render 0`
  meshes, which the game hides too; the GPU run C showed them as blank
  Ready cells). A picture waiting for the game's programs shows the kit's
  `Making` (the kind's icon), never a blank cell. The Gallery tab's
  header lays out by width, never overlapping: the filter (104), Find,
  then the count and the slider in the room left; under
  `gallery::ONE_ROW_FROM` (370, the toolset palette's measure) or
  without 64 for the slider, the count and the slider take a row of their
  own (run C had the slider over Find in a 330-wide tab). Pictures are kept by what they are of
  (`Pictured::Resource`, `Pictured::Creature`); those unseen for two
  frames go past 512 kept (never one asked for in the frame); all go on
  Refresh, a folder or hak added, the game folder changed, a watched file
  changed or the library's layers changed (`Viewer::data_changed`,
  `Pictures::begin_frame`), one when its model's ASCII is hot-reloaded.
  The painter's viewport lets go of its textures every 64 pictures.
- **Tests**: lib tests (`gallery::tests`) drive `Viewer::ui` without a
  GPU: 32,832 listed resources, in the Left Dock at 1600 by 900 and as a
  tab at 3440 by 1440, scrolled to the end and back, ask in every frame
  only for the cells in sight and a row (and make at most 8); the switch,
  a click, the arrows, Enter and a double click; Open as Tab and opening
  from it; a failure and a picture waiting for the game's programs;
  Refresh letting go and opening keeping them; drawing at every size in
  both themes; shrinking textures. `tests/app.rs`'s
  `the_resources_gallery` and `tests/screens.rs`'s `gallery_panel` and
  `gallery_tab` (`m6-gallery-*`) run on the GPU.

Upstream needs (the viewer's workarounds in place):

- The kit has no List | Gallery control of its own: the viewer pairs two
  `IconButton`s, as the toolset's palette does.
- A picture cache over a painter trait: the kit's
  `pictures::PaintedPictures` and `PicturePainter` since 5.4.0, which
  the viewer uses (gap closed; §10.10). Still missing: a way to read a
  failed picture's reason without asking for it (`get` takes `&mut`
  and counts as an ask), so `Pictures::error` keeps the reasons itself.
- `GridOutput` says what the keys moved to and activated but not a
  double click: the viewer reads each cell's response itself.

Left: the hover enlargement beside the dock (`show_beside`, the board's
"NWN, Haedraline / Model c_haedraline" card): the cell's tip says what
and where from instead. Pictures are made on the UI thread within the
budget, not read apart on threads as the toolset's are (a second
`Library` would be needed); a large model can make one frame slow while
it is drawn. Walkmeshes have no picture (the stage draws them as an
overlay). Pictures follow neither the window's Game shaders switch nor
its Shadow (the command line's shot, as the toolset's thumbnails).

### 10.9 The rest of the redesign (M6 part D, 2026-11-25)

The items part B left (§10.7), built on `mg-uikit` 5.3.0:

- **Timeline** (`panels::timeline`, `panels::scrub`): one transport row,
  the board's (`Viewer.html`): the Animation combo (150; no list of
  animations), Pause or Play joined to Restart (`IconButton::joined`),
  Loop | Once (`segmented`), and at the right the Speed slider (180, the
  kit's `slider`, only where there is room) and its number. Under it the
  scrub bar across the panel's width (an egui slider named "Time"), the
  time's number and "of X.XX s", the events as ticks in the warning
  color, and a seconds ruler whose step (0.05 s to 60 s) keeps its marks
  at least 120 apart (`ruler_step`).
- **Texture** (`texture.rs`): the header is an `EditorHeader`: the
  channels (RGBA, RGB, R, G, B, A, as a segmented row) at the left, Mip
  (grayed out without mip levels) and Zoom at the right, each a mini slider (60)
  and a number (48), going under More where the header is narrow. The
  caption line (24 high, the panel's fill, a soft rule under it) gives
  the name and the format, size, mip levels and alpha.
- **Inspector** (`panels::inspector`): its sections (document, Creature,
  PLT colors, Material, Tileset, Model, Node) in the kit's `FormColumns`.
  The Creature section and the PLT colors are the board's `.pair` grid
  (`ViewerCreature.html`: label 68, value 84, 8 apart; two pairs a row
  from 328 wide, one in the 280 tabbed dock and in a column of the wide
  Right Dock (327); Gender's segmented control across its own row). For
  the two pairs the Right Dock opens 352 wide between the tabbed and
  the wide layouts (`shell::RIGHT_DOCK_WIDTH`, the viewer boards'
  `--right-w`), not the kit's 320, whose room (307) holds one pair a
  row; ruled by the orchestrator on 2026-11-25 ("Right dock: 352, per
  the boards"). Moving panels between the docks goes beyond the
  toolset, which does not; the owner ruled to keep it ("Viewer drag:
  keep", 2026-11-26). A color (`palette::pick`) is the kit's
  `paint_swatch_button` (28 wide with its padding) showing the color's
  tones and a combo (52) with
  its number; both open the same popup, the kit's `palette_swatches`
  (176 colors, sixteen a row, the current one outlined). PLT colors'
  button reads Reset Colors. A Model section gives the shown model's
  name, classification, supermodel, nodes, faces and vertices and
  animations.
- **Panels between docks** (`shell::drag_source`, `drop_target`,
  `drop_panel`): a side panel's `PanelHeader::draggable` header or a
  Bottom Dock `DockTabs::draggable` tab drags; each dock (each column of
  the wide Right Dock) records its rectangle as a drop zone, and a folded,
  closed or empty dock takes a band 96 wide along its edge of the editor
  area. The zone under the pointer is outlined in the accent on a
  Foreground layer; release moves the panel there (`Shell::move_panel`),
  Esc lets go. A header's or tab's context menu does the same by words
  (Move to the Left, Right (its first or second column in the wide
  layout) or Bottom Dock; Reset Layout). A dock with no panels left is
  not drawn. Parity of mechanism, not of feature: the toolset never moves
  a panel between its Left, Right and Bottom docks (its `Panel::dock` is
  fixed); its drag only rearranges the area editor's Right Dock
  (`AreaDropZone`, the accent preview on a Foreground layer, drop on
  release, a context menu). The viewer uses the same mechanism across its
  three docks, as the brief asks.
- **The layout kept** (`Settings::layout`, `settings::Layout`, version
  1): the panels moved from their default dock (by `Tab::key`), the
  user's own folds of the side docks and whether the Bottom Dock is
  closed, the Bottom Dock's and the tabbed Right Dock's front panel, the
  Left Dock's widths (list and gallery), the Right Dock's (narrow and
  wide), the Bottom Dock's height and the seams between stacked panels,
  and the editor area's groups (their tabs in order, the front tab and
  share). Kept as the toolset keeps its sizes (`Option<u32>`, forced on
  each frame, captured when the edge is dragged), so a narrow window
  never overwrites a wide one's sizes. A layout of another version, or
  one that does not read, is the default (`lenient_layout`: the rest of
  the settings stay), as is one naming panels, docks or sizes that do not
  exist. The width rules still apply on top, as the toolset's
  `shell_migrate`: a layout kept at 1920 opened at 1280 folds the Left
  Dock and tabs the Right; only a fold made by hand is kept. The first
  run is 1440 by 900, the default layout.
- **Tests** (lib, no GPU): `settings::tests::the_layout_is_kept_and_garbage_loads_the_default`;
  `shell::tests::the_layout_round_trips_through_the_settings`,
  `an_old_or_garbage_layout_opens_the_default`,
  `a_panel_dragged_from_left_to_right_stays_after_a_save_and_load`,
  `panels_move_to_folded_and_empty_docks`,
  `the_width_rules_fold_a_dock_whose_layout_came_from_a_wider_window`;
  `palette::tests::the_swatch_grid_picks_a_color`;
  `panels::tests::the_scrub_bar_seeks`, `the_ruler_steps_as_the_board_s`,
  `the_creature_grid_stands_two_pairs_a_row_where_they_fit`;
  `shell::tests::the_inspector_holds_two_pairs_a_row_in_the_default_layout`;
  `shell::tests::the_window_tests_drag_and_menu_points_take_the_panels`
  (the window test's drag by `Shell::first_header` and `zone`: the docks'
  and panels' accesskit groups carry no bounds, so kittest's `rect()`
  cannot take them);
  `texture::tests::the_texture_header_and_caption_line`. On the GPU:
  `tests/app.rs`'s `panels_are_dragged_between_docks` and the Timeline's
  labels and scrub in `a_click_opens_and_one_frame_loops_are_a_pose`;
  `tests/screens.rs`'s `part_d` (`m6-d-*`).

Upstream needs (the viewer's workarounds in place):

- Drop zones and the drop preview: the kit has `stack::DockDrop`,
  `StackDrop` and `paint_drop_preview` since 5.4.0 (gap closed in the
  kit). The viewer outlines with `paint_drop_preview`; where a panel
  lands stays `shell::drop_target`, a whole dock or its 96-wide band:
  `StackDrop` finds zones within a section (its bar, its top or bottom
  30%, half the section outlined) and takes nothing on a pane with no
  sections, which would change what the drag shows and does (§10.10).
- A layout record: the kit's `stack::KeptLayout` since 5.4.0 keeps a
  section's front panel and shares, a column's width and a folded front
  by editor kind, none of the viewer's fields (docks, folds, sizes, seams,
  editor groups), so `settings::Layout` stays the viewer's (gap still
  open for the viewer: a kit `DockLayout` with `restore(&Yields)` and
  `capture` would serve both).
- Stacked panels and columns (§10.7).
- No labeled mini slider with its number as a header item: Mip and Zoom
  are `Item::custom` with `.more()` fallbacks, as `mg-ui`'s Appearance
  Gallery header builds its size slider (`appearance_gallery.rs`). A kit
  `Item::slider(label, value, range, width)` with its number would serve
  both.
- No pair grid with a spanning row (the board's `.pair`): an egui `Grid`
  with the spanning row drawn before it (`panels::pairs`), as `mg-ui`'s
  blueprint forms lay out their own `egui::Grid`s with a narrow and a
  wide column count (`blueprint/creature.rs`). A kit `form::PairGrid`
  (label width, pairs a row by width, a spanning row) would serve both.
- The swatch and combo pairing (`palette::pick`) is app code, as the
  toolset's `palette_color` is `mg-ui`'s: the kit has the swatch button
  and the swatches grid but not the pair. The combo's popup id is
  derived from egui's `IdSalt` hashing (`make_persistent_id(IdSalt::new(salt))`),
  which a kit control would hide.

Left: none of the brief's five items. Dock panels still cannot be closed
one by one (the toolset's cannot either).

### 10.10 Moonglow Toolset 5.4.0 (2026-11-26)

The pin moved from v5.3.0 to v5.4.0. One test's `mg_preview::Preview`
initializer took the two new fields, `overlay` and `effect_lights`;
nothing else changed in the viewer then. The owner ruled "Viewer
lights: add later" (26 Nov), and the stage uses them now, as the
toolset's previews do
(`a_torch_bearer_raises_his_arm_and_lights_around_him`):

- **Overlay**: an actor plays `Actor::overlay` (`torchl`, a torch held in
  the left hand) over whichever animation it plays, moving only the
  nodes it keys (`anim::locals_layers`); the parts it wears play it too
  (`anim::pose_worn_layers`, a robe's sleeve with the raised arm). At
  rest, none.
- **Effect lights**: each item Light property's effect model gives its
  light nodes as the effect's animation leaves them at its end
  (`fx_light_clr`'s `Yello_20m`), at the node named and the offset from
  there, casting shadows as progfx.2da says. The viewer places it at that
  node each step; the toolset places it once, where the node stands at
  the start of the idle (the same place unless the node moves). The
  Model lights switch turns it off with the model's own.
- **A held item's emitters** stand as its `equip` animation leaves them,
  as the client keys them and `mg_preview` does (`Actor::held`: an item
  part in `rhand`, `lhand` or `lforearm`): `it_torch_000`'s flame and
  smoke are born at rate 0 at rest and only its `equip` keys them, so a
  held torch showed no flame before (owner: "Torch flame: fix";
  `a_held_torch_burns`).
- **Framing** (owner: "Viewer framing: meshes"): pictures, galleries,
  sheets, turntables and the window's Frame are framed as the toolset
  frames a preview (`Stage::shown_points`): on the drawn meshes, the
  particles only where no mesh is drawn (an effect of particles alone),
  then the hidden meshes and walkmeshes. Before, the particles always
  counted, and a torch-bearer's picture took in its smoke; now a
  brazier's flame can rise past the picture's top, as in the toolset
  (`framing_takes_particles_only_where_nothing_else_is_drawn`). Clips
  keep their own choice (`--frame clip` takes in every particle).
5.4.0 brings the kit's `stack` (StackLayout, StackDrop, the stack
geometry, KeptLayout), `pictures` (PaintedPictures), the PanelHeader
badge and `shell::doc_tab_close`. What the viewer moved onto, with
nothing a user sees changed:

- **Pictures** (`gallery::Pictures`): the cache is the kit's
  `PaintedPictures<Pictured>` (asking, `Budget { 4 ms, 8 }`, 512 kept,
  `Retry { 50 ms, 20 s }`); the viewer's `Painter` with the frame's
  library is the kit's `PicturePainter` (`gallery::Painting`). While a
  picture waits for the game's programs (one drawn in this frame, or in
  the last 50 ms), every other waits undrawn unless asked for as drawn,
  so one model is drawn per try, as before
  (`while_one_waits_the_others_are_not_drawn`); the kit's budget may run
  a few frames that draw nothing in between. Kept beside the cache: the set asked for in the
  frame (a cell in sight is in the grid's `ahead` too), the failures'
  reasons, the layers check and the painter's `forget`. At 20 s a
  picture is asked for as drawn, and `still_unwaited` always reads it
  back, so the kit's "Not drawn within 20 s" never shows: the cell shows
  the picture as drawn, as it did. Each waiting picture in sight now has
  its own 20 s clock (before, only the first in line had one), and the
  first in line is drawn again 50 ms after the last try, not at every
  frame.
- **Drop preview**: `stack::paint_drop_preview` (the same tint and rim).
- **Document tab close button**: `shell::doc_tab_close`.

What stayed the viewer's, and why:

- **Stack arrangement, operations, geometry and drop targets**: the
  viewer's docks hold no `StackLayout`. A panel stands in a dock by
  `shell::place` and the panels moved (`Shell::moved`), in a fixed
  order; a drop lands on a whole dock or its band. The kit's zones
  within sections, its equal shares and 80 least would change what a
  drag outlines and does and how high the stacked panels open.
- **Kept layout**: `KeptLayout`'s fields hold none of
  `settings::Layout`'s; the record and its version (1) are unchanged, so
  a part D layout loads as it did
  (`settings::tests::a_part_d_layout_still_loads`).
- **Badges** (kept until the owner ruled): `PanelHeader::badge` draws
  them after the title, where the viewer had the diagnostics counts at
  the header's right end. The owner ruled "Viewer badges: kit slot"
  (26 Nov): the counts are the header's badges now, after the title
  (`the_ascii_tab_s_dot_and_the_diagnostics_counts` holds where they
  stand).

### 10.11 Moonglow Toolset 5.5.0 and egui 0.37 (2026-11-27)

The pin moved from v5.4.0 to v5.5.0, and with it egui, egui-wgpu and
egui_kittest to 0.37, egui_commonmark to 0.26 and egui_dock to 0.22 (the
crates.io release: the toolset's vendored patches do not reach the
viewer). egui takes `default_fonts` and `monochrome_emoji_fonts`, eframe
`accesskit` and `system_fonts`, as the toolset's do. What changed in the
viewer:

- **Renames**: `egui::Id::new` is `Id::unique` (the same id),
  `Ui::id` is `Ui::scope_id`, `WidgetType` is `Role` (`ColorButton` is
  `ColorWell`, `Other` is `Unknown`), a scroll's `state.offset` is
  `clamped_offset()`. mgv-stage's `Scene` takes `boxes` (none).
- **Panel ids**: egui 0.37 keeps a panel's state under its salt within
  the ui it is shown in (`ui.scope_id().with_salt(...)`), not under the
  value given to `Panel::left`. The docks' sizes, forced each frame
  through `PanelState`, went unread and every dock opened at its default
  until `shell::panel_id` found the real id
  (`the_layout_round_trips_through_the_settings`).
- **The kept layout is the kit's `stack::DockRecord`** (version 2): the
  docks named as the kit names them (`left`, `right`, `right-2`,
  `bottom`; a closed Bottom Dock is folded), the sizes by name (`left`,
  `left-gallery`, `right`, `right-wide`, `bottom`), the seams, the editor
  groups. A version 1 layout (M6 part D to 0.4) is read once and moved
  over (`a_part_d_layout_moves_to_the_kit_s_record`); garbage or another
  version opens the default, the other settings loading all the same.
  Going back to 0.4 after this opens the default layout once.
- **Pictures**: a failure's reason is the kit's `PaintedPictures::failed`;
  the gallery's own map of reasons is gone.
- **Accessible names**: egui_kittest 0.37 fails a test on any input with
  no name. The viewer's combo boxes with no label beside them are named
  (Type filter, Lighting rig, Effect size), and egui_dock is the
  toolset's patched 0.22.0 (`[patch.crates-io]` on the same tag), whose
  separators are named Resize; crates.io's leaves the editor area's
  splitter nameless.

Not taken: the kit's `stack_seams_least`. The viewer's docks stack their
panels in egui panels of their own (§10.9), not in a `StackLayout`, so
the kit's seams have nothing to hold.

### 10.12 Moonglow Toolset 5.6.0 and 5.7.0: animated objects in the viewer (M5, 2026-11-28)

The toolset's animated objects (its `docs/animated-objects-proposal.md`,
M0 to M4) moved the player and the visual effects' rules into
`mg-preview`; M5 puts the viewer's stage on them.

- **The pin**: v5.7.0 (M5 began on v5.6.0) for the crates and the egui_dock patch. The key
  light has no `shadow_radius` (it casts none).
- **Effects** (`mgv_stage::vfx`): the rows, `progfx.2da` rows, sizes and
  hooks are `mg_preview::vfx`'s, as the game client showed them. Hooks go
  by the target's kind (`Target`): a blueprint's, or for a model shown
  alone `vfx::target_of` (a door by its classification, a creature if it
  stands or walks in the game's animations, else a placeable). A model
  whose hook its target lacks is not drawn; a creature's ground is its
  origin; the `S` column is never read (a small target takes the `M`
  model); an empty `Type_FD` is a duration effect; a beam lasts. What
  each model plays is `vfx::sequence` and `vfx::lasts`.
- **The player** (`mgv_stage::Player`): the toolset's `play::Player`
  inside a thin wrapper for what the Timeline does that it has no call
  for: a time set by hand (`seek`) and the mode changed where it is
  (`set_mode`), both by playing the animation again from that time; and
  one speed kept from one animation to the next. Blends stay the stage's
  (when the animation's name changes), so a time set by hand does not
  blend; the player's own `blend_weight` is not read. `None` is the
  rest pose (the stage gives the player no idle).
- **An effect's model alone** plays as one fired at a location: its
  `impact` once, held at its end; with none, its `duration` looped
  (`subject::default_sequence`, `vfx::sequence(.., fired: true)`). It
  stays held rather than going, as the area scene lets it, so the window
  and a picture still show it. Pictures and galleries of effect models
  with both an `impact` and a `duration` change with it.

For the toolset (§10's upstream list): `play::Player::seek(time)` with no
blend, and `play::Player::set_mode(mode)` in place, which the wrapper
does by playing again.

- **Previews through `Composed`** (the owner's rulings on the proposal's
  open question 1, "Viewer M5 dangly: c"): a blueprint or appearance row
  is composed by `mg_preview::compose::Composed`, as the area view
  composes it, and the stage keeps one actor per composed model (a
  *figure*: the base first, then its parts) so the Outliner, Inspector
  and picking still see each model. Each step the stage plays the base's
  animation on the toolset's player, samples and blends `Composed`'s
  pose (a blend starts when the animation's name changes, over the
  animation's `transtime`), and writes each actor's world, pose and
  state from `Composed::instances_posed`; particles come from
  `Composed::emitting`. What changes with it (see the sweep below for what is shown): a
  part whose model lacks the base's animation plays none (no fallback to
  `creadyl`, `cpause1` or `pause1`), a part whose attach node the base
  lacks is not drawn, and the Outliner shows `Composed`'s stand-in nodes
  where a part rides the skeleton (`on_skeleton`). Kept the viewer's:
  worn parts' own materials (`worn_renames`, §10.4), carried lights and
  effect lamps recomputed each frame, and a reload that recomposes a
  figure whose models changed.
- **Dangly meshes** swing by the toolset's `Composed::swing`, drawn by
  `Composed::instances_swung`, in the model's own space by the client's
  rule (reach `displacement` × (1 − c / 255), stiffness growing with c,
  `period` damping, 0 and 255 fixed): what an animation moves swings,
  the object moving through the world does not. An actor outside a
  figure (a model alone, an effect's) swings by `mg_render::dangly` in
  its own space, by the same rule.
- **The sweep**, done again on 2026-11-29 at one fixed camera per subject
  (a render frames itself to its subject, so the first sweeps, reported
  here as 76 visible changes, hid whole bodies moving). 1,582 stock
  blueprints, the build before `Composed` (d5881a5) against 0.6.0: 382
  pictures differ, 171 stock ones visibly (over 20 pixels by more than 8
  levels). By the commit at which each changes:
  - 2a886d9 (`Composed`): 124 bodies stand higher or lower (95 change in
    nothing else). 0.5.0 played a supermodel's animation at the creature's
    own `setanimationscale`; `Composed` multiplies the chain's
    (`mg_mdl::animations_scaled`). All 124 shifts are the models' scales
    times the root key to 0.0001 m, and the 1,458 others move nowhere. The
    rule is the toolset's finding from the client on placeables; these
    creatures were not compared with the client.
  - 2a886d9: a mounted rider's shield (`x3_hummount001`) is not drawn:
    phenotype 3's `pmh3` has no `lforearm` (0.5.0 drew it at the model's
    origin). The rider and the horse do not move. **Unexplained** as to
    the game.
  - 2a886d9: a tail whose `tail` node the base lacks is gone (stock `Tail`
    68, a horse: bodak, bone and clay golem, minotaur chief; 153, orc
    chief). Read in the models; what the game draws is **unexplained**.
  - 2a886d9: held items' skins (strings, lashes) gone; back at the
    toolset's 0d5fae9d, with bows in the left hand and crossbows raised
    (the toolset's client finding).
  - 0d5fae9d: flails' and morningstars' heads are posed by their own
    `default` (13 blueprints, the stinger's heavy flail among them).
    **Unexplained** as to the game.
  - b78c80d6, its `mg-render` half: gargoyles, stone golem, gelatinous
    cube, and 65 placeable and door models. See-through meshes' draw order
    is the likely rule, not isolated; e9f82cbb changes the cube again.
  - 5.5.0 to 5.6.0 (e4826d09, 85d7e9e5: a soft particle's foot): 7
    blueprints, before the base above.

  Appearance rows (838, 818 with something to draw): 56 change visibly;
  placeable and door models (1,499 drawn): 65. Earlier reports of these as
  unchanged were on 5.6.0 and, for appearance rows, framed to the subject.
  M5 waited for the toolset's held-item fix (the owner's ruling, "Viewer
  M5 skins: wait for toolset fix"). The client comparison of the shield,
  the flails, the tails and the shifts is Engine's and is not done.


### 10.13 Tidy-ups at Moonglow Toolset 5.7.0 (2026-12-02)

The owner's rulings ("Tidy-ups: go", "Driver in key: yes", "mgv batch:
gallery"), first part, at the current pin:

- **The release names the compiled programs.** Both programs call
  `mg_core::release::set` with their version at startup, so the toolset's
  program cache (`mg-shader`) compiles anew for each viewer release.
- **Gallery keys follow what a picture draws.** `input_hash` now hashes,
  besides the item and the camera: for a model file, its bytes, its
  supermodels and the textures it and they name, a file beside it before
  the library's (as the library finds them once the file is opened); for a
  creature, the toolset's `Preview` of its row and every part's model,
  supermodels and textures; for a model by name, the same through the
  load order. A texture is hashed in every type the game may take it from
  (MTR, DDS, TGA, PLT, TXI). These are predicted inputs; the reads the
  stage really makes come with the upstream hook (below).
- **What draws it is in the key** (`Drawn`): the viewer's version, the
  toolset's commit (from `Cargo.lock`, by `build.rs`), the game's build
  (`bin/*/build.txt`, `Library::game_build`) and the graphics adapter
  (name, vendor and device, type, driver and its version, back end). A
  driver update redraws a gallery.
- **`mgv gallery --verify-cache`** draws every kept picture again and
  compares the bytes; a picture that differs is named, drawn anew and the
  run fails. `Run::stale` lists them.
- `mgv render` keeps no pictures, so it has no key; its compiled
  programs are keyed by the release (above).

Not in the key yet, for a reason: shaders from a hak (the stage's reads
are not recorded at this pin) and the creature rules' fallbacks
(`part_fallbacks`, worn renames) beyond what the `Preview` names. Both
come with recorded reads, wanted upstream: a resource hook on the
library's `ResMan` that lists what a render read.

Tests: `a_file_s_key_follows_what_it_draws` (unit: a texture it names,
its supermodel's texture, its supermodel, a model by name through a
folder layer, the drawn key; a texture it does not name changes nothing),
`a_creature_s_key_follows_its_parts` (corpus: a part's model overridden
in a folder) and `verifying_the_cache_finds_a_changed_picture` (GPU: kept
pictures drawn again are equal; one replaced on disk is named and redrawn).
`the_game_build_is_read_from_bin` reads the build file.


### 10.14 The gallery as the batch path (2026-12-02)

The owner's ruling "mgv batch: gallery": sweeps run as galleries, one
library and one GPU device for the whole run, not as a new command.

- **`list:FILE`**, a source of items a line: what `mgv render` takes
  (a model's name, a blueprint's `name.utc`, `.uti`, `.utp` or
  `.utd`, a file, `appearance:ROW`), then optionally a box (six
  numbers, meters) to frame it on. Ids are the inputs' names made safe for
  a file name, unique in order. A bad line is an error naming its line; a
  line naming nothing becomes an item that reports why.
- **Blueprints are gallery items** (`What::Blueprint`): shown as
  `mgv render` shows them, keyed like creatures on the toolset's
  `Preview` (`subject::blueprint_preview`, shared with the stage) and
  every part's model and textures.
- **A fixed box per item** (`Frame::Box`): the camera fits the box's
  corners from the shot's angle and the subject's front, so what is drawn
  does not move it. A placeable's front comes from its animations, so a
  box alone can still turn with the model; a sweep runs from recorded
  cameras (next).
- **The camera in the manifest**: every item records its `input` and
  `camera` (target, distance, yaw, pitch, field of view, front), and a
  boxed item its `box`. A manifest given as the list
  (`list:before/manifest.json`) draws each item from its recorded camera
  (`Frame::Camera`) verbatim: two builds, two load orders, picture for
  picture. Entries kept by an incremental run keep their camera; one
  from a manifest without cameras is drawn again.
- Contact sheets take the same frames.

Not done, not asked: per-item shot settings (time, animation, size).

Tests: `lists_are_read_line_by_line`, `cameras_round_trip_through_the_manifest`,
`the_frame_is_in_the_key` (unit); `a_blueprint_s_key_follows_its_parts`
(corpus); `a_gallery_from_a_manifest_keeps_its_cameras` (GPU: a list of a
boxed placeable, a blueprint and an appearance row; drawn again from its
manifest, the same cameras and bytes; another model under the placeable's
name drawn from the same camera; every kept picture verifies).


### 10.15 Locks when asked: planned (2026-12-02), built at §10.29

The owner's ruling "mgv locks: when asked", and the orchestrator's on the
plan. Nothing is built until a toolset release carries `mg-lock` (the
owner's word); it lands with that pin move, with `Scene`'s new `fills`
(`Vec::new()` in `mgv-stage`) past v5.9.0.

- **Without `--lock`, mgv takes nothing**, whatever the environment says,
  and the GUI never locks (`docs/locks.md`: the owner's window never
  waits). A caller's `MOONGLOW_LOCKS_HELD` alone never makes mgv take a
  lock: a test binary or a script holding the quiet lock that runs mgv
  would otherwise queue for GPU slots it never asked for.
- **`mgv --lock`** (a global flag), for the commands that open a GPU
  device (render, turntable, clip, gallery, sheet): the quiet lock shared,
  then one GPU slot, in the machine's order, for the command's life (a
  gallery one slot for its run). What `MOONGLOW_LOCKS_HELD` lists is not
  taken again (`order::held_by_ancestors`, `order::check`); where it
  lists `gpu`, no slot is taken: the caller's slot covers the run, and a
  second could deadlock holders each waiting for one more.
- The slot count is `mg_lock::slots::count()` (asked of the toolset:
  `MG_TEST_GPUS`, else 4, shared with mg-testkit-gpu); mgv never reads
  `MG_TEST_GPUS` itself.
- Only the `*_in` APIs that return `Result` (`quiet::share_in`,
  `slots::take_in`), never those that panic. A refusal or an order error:
  its message on standard error, exit status 75. Waiting lines on standard
  error; the wait is `common::wait_limit` (`MOONGLOW_LOCK_WAIT`).
- Programs mgv starts (the engine compiler back end) are told what is held
  (`order::told` in `MOONGLOW_LOCKS_HELD`).

Tests: the decision as a pure function (flag, environment: what to take),
with no flag, the flag alone, the flag under a caller's `quiet`, and under
its `gpu`; and a command-line test with a scratch `XDG_STATE_HOME`: the
quiet lock held alone, `mgv --lock render` with `MOONGLOW_LOCK_WAIT=0`
exits 75 while `mgv render` runs.

### 10.16 `mgv info` on the toolset's texture walk (2026-12-05)

The owner's ruling "mgv walk: yes". `mgv info` lists a model's textures
with the toolset's walk, `mg_preview::files::Gatherer`, the walk of
`mg model-files` and of the toolset's Appearance Gallery (its
`files::textures`), so the three list the same textures for a model.

- **The pin.** The walk and the API below are in Moonglow Toolset
  5.18.0: every toolset crate and egui_dock are pinned to the tag
  `v5.18.0` (`git = "https://github.com/jadzziaa/moonglow-toolset"`). Until
  that release they were pinned by path to the local repository, as at
  §10.12. From v5.7.0 the viewer needed one change:
  `Scene`'s new `fills`, none here (`mgv-stage`).
- **What comes with a model now.** Its own textures and materials, and
  those of the models its emitters throw (the stock
  door `dwc_gen_02` gets `plc_rck` from its emitter's chunk model
  `plc_chunk_s01`), and those its materials (`.mtr`) and TXI files name.
  `standardmaterial`, the default name 3D tools write into a texture slot,
  is never listed (`files::DEFAULT_MATERIAL`, in any case).
- **From the model as read.** The walk starts from the nodes of the model
  `mgv info` opened (its own textures, chunk models and supermodel), not
  from its name in the load order: a file opened from disk need not be
  found under its name (a name longer than 16 characters).
- **The toolset's API.** The viewer had copied the walk's match over a
  model's nodes, since `Gatherer` walked a model only by its name. The
  toolset now has `Gatherer::add_read_model(&Model)` (a model already
  read, walked as `add_model` walks one by its name, without its own
  file) and `Gatherer::texture_names()` (every texture named, found or
  not, lower case, with whether it is missing): `mgv info` calls them,
  and the copy is gone, so it follows the walk when the walk gains a
  source (the owner's ruling "walk API: separate branch after merge").
- **The JSON keeps its fields and shapes.** `textures` (names, sorted)
  and `missing_textures` change in value: names are as the game reads
  them, lower case and cut to 16 characters; a texture is missing when
  the load order has no MTR, image, PLT or TXI of its name (it was: no
  image the renderer finds), so a material or a TXI alone is no longer
  said missing. A missing chunk model or supermodel is not a texture and
  is not listed.

Tests: `info_s_textures_follow_chunks_and_skip_the_default_material`
(authored models: an emitter's chunk with its own texture, a
`StandardMaterial` bitmap, two textures found nowhere, listed sorted,
the file named past 16 characters) and `info_lists_the_toolset_s_textures`
(the game's `dwc_gen_02`, `plc_a01`, `tdm01_a01_01`, `pmh0_chest001` and
`c_drggreen`: the same lists as `files::textures`; for the door `plc_rck`
in, `standardmaterial` out, `fxpa_cloud02` missing).

### 10.17 A supermodel's textures are not the model's (0.7.1, 2026-12-06)

Reported by a builder's library check: with 0.7.0, `mgv info` of a
creature with no textures of its own listed dozens (its animation
supermodel's: belt, cloak and body-part meshes), and a check that counts
`missing_textures` failed on many models it had passed, with the same
haks.

- **The cause.** 0.7.0 took the toolset's shared walk (§10.16), which
  followed a model's supermodel with the whole walk of a model. 0.6.0's
  own walk read the model's nodes alone. The engine takes a supermodel's
  animations and skeleton and draws none of its meshes: stock `a_ba`
  names 39 textures and the game has files of 2.
- **The fix is the toolset's** (Moonglow Toolset 5.19.0): `Gatherer` follows a supermodel chain for its
  links' model files only, so `mg model-files` keeps the supermodels'
  models and leaves out their textures, and `mgv info`, the Appearance
  Gallery and `mg haks` list what the model draws with. Every toolset
  crate and egui_dock are pinned to the tag `v5.19.0`.
- **The fields are unchanged.** `textures` and `missing_textures` are
  what the model draws with; no field for a supermodel's textures (no one
  reads one; `mgv info a_ba` lists a skeleton's own).
- **Against 0.6.0**, on a large builder's hak set: the missing list
  returned to about 0.6.0's size. The few new entries are real gaps:
  names that a material's `textureN` slot (normal, specular, roughness
  and height maps) or a TXI's `envmaptexture` gives and that no layer
  has a file of; the game loads both, and 0.6.0 did not read materials
  or TXIs. A few PLTs that 0.6.0 said missing (it looked for an image
  only) are found. `textures` is longer than 0.6.0's for the same
  reason: the maps that materials and TXIs name, and emitters' chunk
  models' textures, which the game draws.

Test: `info_lists_the_toolset_s_textures` also checks the stock `c_ghast`
(supermodel `c_ghoul`, then `a_ba`): its own texture alone, none missing.

### 10.18 A texture behind the stage (V3, 0.8, 2026-12-07)

The owner's ruling on the Viewer ideas (TR-order A: V3, V6, V2, then V1
for 0.8). The stage's background is a color, as before, or a picture:
a texture of the load order by name, or a TGA, DDS, or PNG file,
stretched over the view or tiled at its own size from its top left
(`mgv_stage::Backdrop`, `Fit`; `Shot::backdrop`; `--background-texture`
and `--background-fit`; the Background popover's Texture row).

No toolset change. The renderer clears its target to the background and
has no public way to draw under the scene, and the Sky slot is V2's. So
the viewer draws the stage twice, on black and on mid-gray (128), its
ground in the same color (`Stage::scene_on`, a ground model kept for
each), and puts the two over the picture in a pass of its own
(`backdrop::Layers`): each pixel's coverage is 1 less the difference
over the gray, taken from the channel that grew most, and its color is
the drawing on black, already multiplied by it; the picture goes under
as `color + (1 - coverage) × picture`. Smoothed edges, see-through
meshes, the ground's shadow (black on black, darker gray on gray), and
added light (a fire's glow, the same in both) come out over the picture
as over a color, and the ground itself is unseen. The gray is mid-gray,
not white: on white an effect's glow was cut off at 255, and the
texture showed dark under it; the channel that grew most is the one
least cut off. A glow brighter than the gray in every channel still
reads as partly covering (the texture shows less under it than added
light would let it). The cost is a second drawing, only while a texture
shows. Every toolset picture stays as it was.

Tests: `backdrop::tests` (the coverage arithmetic, a glow cut at white,
a name or file not found); `stage.rs`'s
`a_backdrop_shows_behind_the_stage` (every pixel against the arithmetic
from the two drawings, the picture's own texel where nothing covers it,
tiled and stretched, the same bytes twice) and
`the_ground_s_shadow_falls_on_a_backdrop` (`plc_a01`: the shadow over
the picture); `app.rs`'s `a_background_texture_from_the_popover`
(Open File, Tile, a name not found in the Log, Clear); the command
line's `a_background_texture_s_arguments`; `screens.rs`'s
`background_texture` (by hand).

### 10.19 Pictures with transparency and key colors (V6, 0.8, 2026-12-07)

The owner's ruling TR-V6 A: a transparent PNG, and one-click key colors
(green, blue, magenta). Built on §10.18's two drawings, with no toolset
change: with nothing under the stage (`backdrop::Under::Nothing`,
`Shot::transparent`, `mgv --transparent`), the pass writes each pixel's
coverage as its alpha and the drawing on black divided by it as its color
(alpha not multiplied in, as PNG keeps it). The renderer's clear stays
opaque: its blending already gives coverage through the two drawings, and
changing every pipeline's alpha (the game's programs included, each held
to the client's pictures) would have touched every toolset picture.

Light added where nothing covers (a fire's glow in the air, the same on
black and on gray) has no coverage, so it takes an alpha as high as its
brightest channel: laid over black it is exactly the drawing on black;
over another color it covers that color as much as it is bright rather
than adding to it, which a PNG's alpha cannot say. The ground is unseen
and its shadow a transparent black. Animated PNGs (turntables, clips)
replace each frame whole, so transparent frames do not pile up.

Key colors: pure green, blue, and magenta (`backdrop::KEY_COLORS`), by
name to `--background` and as three buttons under the Background
popover's color picker (one click: the color, and the texture taken away).
The ground is drawn in the background's color, so a key color shows
under the model and its shadow darkens it, as a key color must.

Tests: `backdrop::tests`'s `transparency_from_black_and_gray`;
`stage.rs`'s `a_transparent_picture` (every pixel against the
arithmetic, laid over black back to the drawing on black, the same bytes
twice) and `a_transparent_fire_keeps_its_glow_and_its_shadow`
(`plc_campfr`); `app.rs`'s `key_colors_from_the_popover`; the command
line's `transparency_and_key_colors`.

### 10.20 A sky box around the stage (V2, 0.8, 2026-12-07)

The owner's ruling TR-V2 (the order A): a sky box on the stage, by
`--sky` and a picker, turning with the camera. No toolset change: the
renderer draws `Scene::sky` and `Scene::sky_fade` around the camera's
eye (`sky_place`, the game's rule, as the toolset's area view gives
them), and the stage now fills them (`Stage::set_sky`, `mgv_stage::sky`).
`sky::resolve` takes a row of skyboxes.2da by number or label and a time
of day (`DAWN`, `DAY`, `DUSK`, `NIGHT`), or a model by name. The fade
(`skyfade1`) takes the background's color, as the area view's takes the
fog's. A sky is kept while the stage is filled again (`Stage::clear`).
`Shot::sky` holds the model's name (plain data, so a gallery's key and
manifest name it); `headless::ready` loads it before every picture.

Three things the area view does not need:

- **The far plane.** A sky box reaches about 1500 m (`sky_001`), past the
  orbit camera's far plane around a small model, so `Stage::camera` takes
  it to `sky::SKY_FAR` while a sky is on.
- **What is under the horizon.** The area view has tiles there. The
  stage's Shadow ground is unseen only because it is in the clear color,
  and over a sky its edge showed against the sky's dark underside. So a
  floor in the background's color (`floor`, the ground's model, lit and
  shadowed by nothing) lies under the ground while a sky is on. It reaches
  only to where the fade is whole as the eye sees it
  (`sky::floor_reach`, from the fade's bowl: 450 m around, whole from 22 m
  under the horizon), so the fade's gradient over the horizon stays. A
  floor out to the sky's reach covered the gradient: the picture showed a
  hard horizon line.
- **One or the other.** A sky covers the background, so `--sky` refuses
  `--transparent` and `--background-texture`, `headless::draw` puts a
  sky first, and in the window a sky removes the texture and a texture
  removes the sky.

The window's picker is the Background popover's Sky row: skyboxes.2da's
rows as one-click labels (a dropdown in the popover closed the popover)
and the four times of day. It lists labels, not the toolset's pictures
of each sky (Select Sky Box): the rows are few and named.

Tests: `stage.rs`'s `a_sky_turns_with_the_camera` (an authored box of
colored sides, no game needed: the side seen follows the yaw, the zoom
changes nothing, the floor is the background, a shot's own background
color too (`headless::ready` gives it to the stage, whose ground and
floor are made in it), the stage keeps the sky),
`a_sky_keeps_the_ground_s_shadow_and_shows_no_edge` (`plc_a01`: from
above the corners are the background and the shadow falls; from low each
side column only darkens, with no step, down to the background; it fails
with the floor too wide or missing) and `a_sky_box_from_skyboxes_2da`;
`app.rs`'s `a_sky_from_the_popover`; the command line's
`a_sky_s_arguments`; `screens.rs`'s `sky`.

### 10.21 Moving pictures of animations, effects and emitters (V1, 0.8, 2026-12-07)

The owner's rulings TR-V1 A (GIF and WebP built in, MP4 and AVI through
ffmpeg where it is installed) and V1-set A (one file per animation, in a
folder; no combined file). `mgv animate SOURCE -o DIR` writes, for each
item: one file per animation of the model (its own and its supermodels'),
`--anim` picking by name or pattern; with `--vfx`, the effects' whole
sequence in one file; a model with neither animations nor effects, its
emitters. No toolset change.

- **Lengths** (`mgv_stage::animate`). An animation as made. An effect:
  for each of its models, what `mg_preview::vfx::sequence` started it on
  (`Player`'s current play and queue): what it plays once, then once
  what it loops, at the player's speed; the longest. Emitters: the
  longest `lifeExp` of the shown models' emitters (-1, forever, or none
  as 1 s; kept to 0.5–10 s), after as long again to fill, so the first
  frame is not empty. With emitters, an animation's file lasts at least
  that long, its fill in whole loops of the animation so it starts where
  it starts alone: the campfire's `on` and `off` are one-frame poses, and
  its flames are the emitters, which start empty.
- **Fresh state.** Each animation is drawn on a stage set up anew
  (`staged_on` with `--anim`), so no blend over `transtime` or particle
  is carried from the one before, and frame *i* is `mgv render --anim A
  --time i/fps` (`a_moving_picture_s_frames_are_its_stills`). Each file is
  drawn twice, once to fit the camera to everything over its length, as
  clips are (`--frame`), once for the frames.
- **Streaming.** `animate::clip_each` gives each frame to a
  `movie::Movie` as it is drawn, so a creature's 172 animations are never
  held at once. GIF frames are written as they come; WebP and animated
  PNG keep the encoded or raw frames to the end (their headers count
  them).
- **Formats** (`mgv_stage::movie`), by extension for `turntable` and
  `clip` too (`headless::apng` is gone). GIF: the `gif` crate (0.14, MIT
  or Apache-2.0), each frame quantized on its own (NeuQuant), disposed
  to the background so transparent frames do not pile up, a pixel less
  than half covered transparent. WebP: `image-webp` (0.2, MIT or
  Apache-2.0, pure Rust) encodes each frame lossless as a still, and
  the viewer writes the animation's container (`VP8X`, `ANIM`, an `ANMF`
  per frame covering the canvas, not blended): libwebp's C library
  (`webp-animation`) would have made the Windows, macOS and Flatpak
  builds compile C. Lossless files are larger than lossy ones;
  image-webp's lossy encoder could give a `--quality` later. Frame times
  are kept in each format's unit (GIF's hundredths, WebP's and APNG's
  thousandths) with the rounding carried, so a loop lasts its length.
  MP4 (libx264, yuv420p) and AVI (Motion JPEG) through ffmpeg, which
  takes raw RGBA on its input; an odd side is padded to even; ffmpeg not
  found is said before any frame is drawn, and one that fails gives its
  last lines (a build without H.264 says so there). MP4 and AVI refuse
  `--transparent`.
- **Bulk.** The source is anything `gallery` takes (`Source::parse`,
  `select`; a manifest's cameras kept), else one input. An item that
  fails is said and the rest are drawn; the run fails at the end.

Tests: `movie::tests` (each format read back: GIF and WebP pixels and
delays, the same bytes twice, APNG delays; ffmpeg missing said; with
ffmpeg, an MP4 and an AVI of an odd size read by ffprobe), checked once
by Pillow as an independent reader; `stage.rs`'s
`a_moving_picture_lasts_what_plays` and
`a_moving_picture_s_frames_are_its_stills`; the command line's
`animate_writes_a_file_per_animation` (names, frame counts, `--anim`
patterns, a list with an item that fails, formats),
`animate_takes_one_or_many` and
`animate_takes_lengths_from_the_game_s_models` (an effect's file, the
campfire's flames).

### 10.22 A whole area in one picture (2026-12-07)

The owner's request (from TDoD's Areas thread, by the toolset's
orchestrator): `mgv area MODULE AREA`, an area's tiles in one picture,
in place of a builder's script that decompiled each tile, joined them
into one ASCII model, and rendered that. No toolset change: the toolset's
crates do it. The pin moves from v5.19.0 to v5.21.0 with it (the owner's
"area: pin 5.21"), so the area is drawn as the 5.21 area view draws it.
The Viewer needed no other change for it: its colors already come from
the context (`ui.tokens()`), which 5.21's user themes set at run time.
Pictures made on both pins: the stock areas and a builder's interiors
the same to the pixel without `--objects`; with it, 49 and 139 pixels of
two stock areas change by up to 8 and 13 of 255, the placeables turned
to the client's tenth of a degree (the toolset's issue 65).

- **Scene** (`mgv_stage::area`). mg-area without its default `edit`
  feature (no mg-edit, no script compiler: the scene alone, as a game
  client takes it) reads the ARE and GIT into an `AreaModel` with its
  tileset, and `AreaScene` loads the models and builds the renderer's
  scene, as the toolset's area view does: its lighting, its tile lights,
  its emitters run ahead as the area view runs them at its first frame.
  The view is `View::of` with the sky box and the tile border off (the
  background's color around the area), `fade` for Fade Geometry
  (tilefade 1 left out, 2 and 4 kept, as Aurora keeps them), and only
  creatures, doors, placeables, and items shown with `--objects`. It is
  drawn by the stage's `Viewport` (the game's shaders by default).
- **Module** (`mgv`). `mg_module::Module::open` (a `.mod` or `.nwm`, a
  folder, a nasher project) and `Module::game_data_over`, which stacks
  its haks in its hak list's order from the install's hak folders and
  the module over them, and reads its talk table; `--hak` and
  `--folder` are put in first at the priorities the library gives them.
  The area's ARE and GIT are read from that load order.
- **Camera.** `Shot::camera_on` over the tiles' corners at their floors
  and 5 m above (`WALL_HEIGHT`), so `--objects` keeps one camera;
  `--yaw -90 --pitch 90` by default (north up, straight down, pitch held
  at the orbit's limit, 88.8°).

Tests: `area::tests` (the framing from above, north up, in a square and
a wide picture), the command line's `area_s_arguments`,
`a_shipped_module_s_area_is_drawn_whole` (Chapter 1's prison: every
tile's model, the same picture twice, `--objects` adds its objects in the
same camera, a missing area named), and
`a_builder_s_areas_are_drawn_whole` (`MG_TDOD`, the first areas of a
builder's project with the user's haks; skipped unset).


### 10.23 mgv area: framing at an angle, exposure, and doors (2026-12-08)

A builder's comparison of `mgv area` (0.9.0) with the script it
replaced found three gaps.

- **Framing at an angle.** A pitched picture filled about a third of
  the frame. Two causes: the camera framed the whole tile grid, and many
  interiors have margins of tiles that draw only black; and a square
  turned by the yaw has a bounding box much larger than the square. The
  camera is now framed in three steps: on the corners of the drawn tile
  meshes' bounds (`drawn_points`, the tiles' scene alone, so
  `--objects` keeps one camera); then twice on a 320-pixel picture of the
  tiles, moved across the view and nearer by the box of the pixels that
  differ from the background (`shown_box`, `reframed`, filling
  `FILL` = 0.94 of the longer side). `--zoom` applies after.
- **Dark interiors.** `--exposure STOPS` scales each color's linear light
  by 2 to that power after the picture is drawn (`exposed`; 0 by
  default, true to the game), and `--even-light` draws with
  `View::lit` off, the toolset's even working light. A key light of 1
  changes a builder's interior little; its cause is not looked into here.
- **A door that could not be made out.** Not a fault. Its door list has one door, and
  it is drawn where the GIT puts it, in the south wall's doorway. From
  above only its edge shows (502 pixels). At `--yaw -60` the near south
  wall hides it; from the north (`--yaw 90`, 120, 30) it shows whole.
  The manual says so.

Tests: `area::tests` `the_shown_box_is_what_differs_from_the_background`,
`a_pitched_view_is_reframed_on_what_it_shows` (a room in a loose,
off-center first framing filled to 0.94 and centered after two passes,
the angle kept), `exposure_is_in_stops_of_linear_light`; the command
line's `area_s_arguments` (the new options) and
`a_shipped_module_s_area_is_drawn_whole` (Chapter 1's prison pitched:
what it shows fills more than 0.85 of the picture, centered).

### 10.24 A map picture of an area, for the module map (prototype, 2026-12-10)

The owner ruled option A for each of the proposal's decisions MM-1 to
MM-13 on 2026-12-10: `mgv map` is in the viewer, on the toolset's crates.

[The module map proposal](module-map-proposal.md) needs an area's picture
at a known scale: `mgv area --map-scale PIXELS` (hidden, a prototype)
draws exactly the area's grid, straight down, north up. Requests to the
toolset, each with the viewer's way to work without it, are in the
proposal's section 6:

- An orthographic camera in `mg-render`. The viewer's way: a camera far
  away with a narrow lens (`mgv_stage::area::map_camera`, field of view
  0.004 radians), its near and far planes 200 m each side of the ground.
- `mg_edit::transition` (what a `LinkedTo` leads to) for the viewer. The
  prototype's scripts repeat the rule; the command would take `mg-edit` as
  a dependency.
- A list of a script's jump calls from the toolset's NWScript parser. The
  prototype scans the text.

### 10.25 Moonglow Toolset 5.23.0 (2026-12-12)

Every toolset crate and egui_dock move from the tag `v5.21.1` to `v5.23.0`,
the owner's order of work ("Viewer order: repin, map, locks") putting the
pin first, before the module map takes `mg-edit` (§10.24). The two releases
change the toolset's editor (the area view's tile tools and header,
context menus, wrapped lines in the script editor); nothing in the
viewer's code changes. Checked on augbench: the whole suite (release and
debug, 182 passed, 19 ignored, the GPU suites on one device), the screens
(14), clippy and rustfmt; and `mgv area` (Chapter 2's `a11_town_farm` and
`a08_barracks` with their objects), `mgv render c_wolf` and `plc_chest1`
give the same bytes at both pins.

### 10.26 The module map, phase M1: the graph (2026-12-12)

[The module map proposal](module-map-proposal.md), ruled option A for
MM-1 to MM-13, is built in the new crate `mgv-map`, between
`mgv-gallery` and `mgv-ui`. Phase M1 is the graph: `mgv map MODULE -o DIR
--graph-only` writes `graph.json` (the areas in the module's order, every
link with its grade, the counts) and opens no graphics card. Without
`--graph-only` the command says the sheet and the web pages come later
(phases M2 and M3, the same release).

- **Static links are the toolset's rule**, not a copy: `mgv-map` takes
  `mg-edit` (a new dependency of the viewer, as the proposal's §6 asked
  for) and resolves each `LinkedTo` with `mg_edit::transition`
  (`linked_in`, `destinations`, `destination`): a door for
  `LinkedToFlags` 1, else a waypoint; among one tag the object the game
  loads last, never the linking object; a destination in an area the
  module's list leaves out is no destination. A trigger stands at the
  center of its outline's box (`waypoint_position`).
- **Scripted links** (MM-7, option A): a door, trigger or placeable with
  no `LinkedTo` whose `OnClick`, `OnOpen`, `OnFailToOpen`,
  `ScriptOnEnter` or `OnUsed` script calls a jump function is graded
  guessed (its strings name objects in exactly one area, another area
  where there are any) or unknown. The scan is of the text
  (`mgv_map::scan`: comments skipped, strings of a tag's length); the
  toolset's NWScript parser listing jump calls stays a request (proposal
  §6). Only the module's and its haks' scripts are read: the game's own
  are generic, and in XP1-Chapter 1 its `x0_evt_trigger` (a henchman's
  `JumpToObject(oPC)`) on 23 triggers would add 19 unknowns and 4 false
  guesses.
- **Never a panic on a broken module**: an area of the list whose ARE or
  GIT is missing or unreadable is reported in `unread` (and as a
  warning) and left out; a module without `module.ifo` is an error.
- Tags and names are text in the module's codepage
  (`GameData::text_codepage`), names through the talk table.

Measured against the proposal's prototype (§1.1, §1.3), the same on every
count: XP1-Chapter 1, 39 areas, 79 static links, none dangling, 23
guessed, 1 unknown; Chapter2, 79 areas, 160 static doors and 14 triggers,
3 dangling, 4 guessed, 2 unknown.

Tests: `mgv-map`'s unit tests on a module they author (both ways through
a door, a dangling trigger, a tag two areas share, a guess and an
unknown, a listed area without files, garbage IFO and GIT, the same
bytes twice), the scan's own (comments, `StartNewModule`'s module, broken
text), the corpus test `the_base_game_s_modules_link_as_measured`, and
the command line's `map_writes_a_module_s_graph`.


### 10.27 The module map, phase M2: the layout, the map pictures, the sheet (2026-12-12)

`mgv map MODULE -o DIR` without `--graph-only` now draws every linked
area as a map picture, lays the exteriors out on one sheet and writes the
stitched PNG. New in `mgv-map`: `layout` (no graphics card) and `sheet`
(one image buffer). New in `mgv`: `map.rs`, the command's body.

- **The layout** is a port of the prototype's `build.mjs`, rule for rule:
  guessed jumps inside one area are dropped; an area is on the sheet when
  it has no interior flag (MM-2); an area with no links leaves the sheet
  and is listed (role `unlinked`, no picture); edge transitions (within
  1.5 tiles of an edge) first, a gap of 1 tile, an area on a placed one
  pushed farther out; groups side by side, the largest first, 3 tiles
  apart; the start is the entry area when it is an exterior, else the
  largest; the `fits` rule as in the prototype (the transition is on an
  edge, the way arrives at the edge that faces it, and the destination
  lies where the transition says). The result is a `Layout`: each area's
  role (`sheet`, `page`, `skipped`, `unlinked`), its scale and place in
  tiles, the lines with `fits`, the sheet's size.
- **The layout file** is `map.toml` beside the module (inside a module
  folder) or `--layout FILE`: `scale`, `[areas.RESREF]` with `at = [x, y]`
  (tiles from the sheet's west and north edges), `sheet = false/true`,
  `skip = true`, and `[[links]] from = "AREA:TAG" to = "AREA:TAG"`. A
  mistake is an error with its line (a syntax error, an unknown key, a
  negative `at`, `at` on an area that is not on the sheet, a scale out of
  4 to 512, a link end that is not `AREA:TAG`, an area the module lacks);
  it never panics. A file link is a new grade `Manual` in `graph.json`
  (counted in `counts.manual`); its ends are the place of a link with that
  tag where the graph has one, else the area's middle. `--write-layout`
  writes the layout, with the file's changes, as `DIR/map.toml` (never over
  the file it was read from), and the written file reads back as the same
  layout.
- **Pictures.** One graphics device and one viewport for the whole run,
  areas in sequence; each full picture is written as `DIR/a/RESREF.png`
  (the bundle's format is still an open question; M3 converts), drawn
  into the sheet and dropped. Sheet areas are at `--scale` (default 64, or
  the file's) with roofs and no fade; a page at the smaller of 1.5 times
  that and the scale that keeps its longer side under 2048 pixels (a
  multiple of 4, at least 4), with the faded parts left out and 1.5 stops
  brighter (MM-6, MM-9). Objects are drawn (`--no-objects`), by day
  (`--night`). `mgv area --map-scale` is public, with its help text.
- **The stitched `sheet.png`** is at half the area scale (32 pixels a tile
  by default) on black; a side over 16,384 pixels lowers the scale and
  prints a message (MM-8). It draws each area's name and the lines between
  exteriors, solid green where the layout fits the transition, dashed
  red where not (MM-13); `--plain` leaves both out. Text is drawn as the
  contact sheets draw it (ab_glyph, the bundled Hack), the 30 lines of
  glyph code copied from `mgv-gallery` rather than shared.
- **`graph.json`** gains `layout` (also with `--graph-only`: it needs no
  graphics card): the scale, the sheet's size in tiles and its scale, each
  area's place and role, the lines with `fits`. The same input gives the
  same bytes. `--json` prints what was written, the counts, lines fitting
  of total, the sheet's size, whether its scale was lowered, how many
  areas are on the sheet, pages, skipped and unlinked. `--png-only` is
  accepted (it excludes the web pages of M3, which do not exist yet).

Departures from the prototype. A skipped area's links leave the map
(areas that only it linked become unlinked). A link from the file is a line
that never fits and does not place an area. A layout file's `at` is applied
after the automatic layout, so the other areas stay where they were and
the lines' `fits` are computed on the final places. An unlinked area stays
off the sheet even if the file says `sheet = true`. `Counts.unlinked` is
recomputed after the file's links.

Measured (release, this machine, base game, objects drawn, every linked
area at full size to disk): the layout matches the prototype's numbers
exactly. XP1-Chapter 1: 4 of 10 lines fit, sheet 1472 by 1472 pixels
(46 by 46 tiles), 6 areas on the sheet, 32 pages, 1 unlinked, 38 pictures
in 2.9 s. Chapter2: 16 of 27 lines fit, sheet 4064 by 2400 pixels (127 by
75 tiles), 15 on the sheet, 62 pages, 2 unlinked, 77 pictures in 6.3 s
(44 MB of PNG). No two areas of the sheet touch. The sheets were looked
at: names are readable, the green lines cross the gaps, the dashed ones
mark the contradictions (Hilltop East's south edge to the Foothills, High
Forest, the three Charwood areas).

Tests: the layout's unit tests on authored graphs (each side with the two
ends level, the overlap push, groups side by side largest first, the entry
and the largest start, unlinked areas off the sheet, `fits` true and
false, a long chain lowering the sheet scale, the page scale, each file
override, a manual link, the bad files and their lines, the written file
read back); the sheet's (a picture shrunk and put, the gap black, a green
line); the corpus test `the_base_game_s_modules_lay_out_as_the_prototype_did`
(the numbers above, no overlaps, the same bytes twice); and, with a GPU,
`a_door_is_drawn_at_its_computed_pixel` (a map picture with objects
differs from one without at the pixel the map computes for a door of
Chapter2's East Road, and not at its mirror image, so north is up and the
formula holds) and `map_writes_the_sheet_the_pictures_and_the_graph`
(Chapter2 at 8 pixels a tile: sheet, 77 pictures, `graph.json`,
`map.toml`, the same bytes twice, a layout read back giving the same
`graph.json`, `--plain` changing the sheet).

### 10.28 The module map, phase M3: the web bundle (2026-12-12)

`mgv map MODULE -o DIR` now writes the web bundle of
[the proposal](module-map-proposal.md) §3.4 and §3.5 (MM-4, MM-5, MM-7,
MM-11, all option A: the command only, no window).

- **The bundle**: `index.html`, `viewer.js`, `viewer.css`,
  `openseadragon.min.js` with `openseadragon-LICENSE.txt`, `graph.js`
  (`window.MODULE_MAP = ...;`), `graph.json`, `sheet.png`, and for each
  drawn area its levels `a/RESREF.EXT`, `RESREF.2.EXT`, `RESREF.4.EXT` (no
  level under 192 pixels wide, at most three). The full-size pictures of
  M2 are no longer written. `graph.js` and `graph.json` hold the same
  data in a bundle run: the graph, `layout`, and `pictures` (for each
  area the scale, its size in pixels and each level's file and size, so
  the page never assumes an extension). `--png-only` writes `sheet.png`
  and `graph.json` (no `pictures`) and nothing else; `--graph-only` is
  unchanged.
- **The code**: `mgv-map` has `bundle.rs` (the embedded files, `encode`,
  the levels, the tiling, `Bundle`), and the page is in
  `crates/mgv-map/assets/` (`index.html`, `viewer.js`, `viewer.css`,
  `openseadragon/`), embedded with `include_bytes!`. OpenSeadragon 6.1.1
  is vendored unchanged, with its license and a README that records its
  source (npm's tarball and its sha512) and the sha256 of the minified
  file; a unit test checks the embedded bytes against it. The viewer is
  the prototype's, ported to `graph.json`'s shape: `normalize` makes the
  prototype's per-area shape from the flat list of links and `layout`;
  the graph view's positions (sheet areas where they lie, the rest
  relaxed around them) are computed in the page, so no float of them is
  in the files. `sha2` (0.10, already in `Cargo.lock`) is a dev
  dependency of `mgv-map`, for that test.
- **Encoding is one function**, `bundle::encode`, which returns the bytes
  and the extension: JPEG at quality 85, by the owner's amended MM-12
  ("Map pictures: A", 2026-12-12). The pure-Rust WebP encoder the viewer
  has (`image-webp`) writes only lossless WebP, 8 to 13 times the size of
  the prototype's lossy WebP (ImageMagick, quality 82) on two Chapter2
  areas; JPEG q85 is about twice it, and the `image` crate (already in
  the build, through eframe) encodes it with its `jpeg` feature, no C
  code and no new crate. The stitched sheet stays PNG. A level is the picture over black (no transparency) and
  the half and quarter are the picture shrunk by area averages from the
  full size, rounded up (`ceil(W / 2^k)`, the sizes OpenSeadragon works out
  for a tiled image).
- **Tiling.** An area with a side over 4096 pixels (a scale over 128 on a
  32-tile area) is cut into tiles of 512 pixels on every level:
  `a/RESREF/STEP/COLUMN_ROW.EXT`, with `cols`, `rows` and the file list in
  `pictures` (a tile `(x, y)` is `files[y * cols + x]`). The page gives
  OpenSeadragon a tile source of its own (`getTileUrl`, `minLevel` 0,
  `maxLevel` the number of levels less one): OpenSeadragon's level
  `maxLevel - k` is the level of step `2^k`, its tile counts are
  `ceil(level size / 512)`, as `getNumTiles` computes them (read in the
  unminified source). The corpus never needs it at 64 pixels a tile, so
  the cutting is tested on a synthetic picture in which every pixel says
  where it is (rows from the top, the last column and row smaller, the
  sizes of the levels, the file names).
- **The page** obeys the `file://` rules (data as a script, no fetch, no
  modules, no CDN, the canvas drawer, tile sources as inline objects).
  The view is in the address (`#a=RESREF`, `#graph`; also `#RESREF`, which
  is tried where a host lets only a plain name through, and read back) and
  the page keeps its own history and Back button as well, so it works where
  the address is refused (a write that does not stick is not tried again).
  Markers are by grade (static: full color by the kind of destination, a
  sheet area or a page; dangling: red with a cross; guessed: hatched;
  unknown: red with a question mark, its script's name in the marker's
  text and in the area's list under "Without a known destination"; manual:
  violet), a click goes to the other end, the arrival point flashes, a
  line says where the reader came from, and Back returns. Also the lines
  between exteriors (dashed where `fits` is false), the graph view with the
  count on each line, search by name, tag or resource name (also the
  areas that are not drawn, with the reason), and each area's list of links
  out and back. Controls are 44 pixels high on a touch screen; the bar
  wraps at phone width.
- **Tests.** `bundle.rs`: the embedded OpenSeadragon, the levels (their
  count and sizes, odd sides), the flatten, the tiling, the same files for
  the same picture. `tests/corpus.rs` (no graphics card): the real writer
  is fed blank pictures of the size the command draws, on XP1-Chapter 1 and
  Chapter2, and the written `graph.js` and `graph.json` are read back: the
  same data; every link's area and destination exist; each end's point,
  at its own area's scale, is inside that area's picture; each drawn area
  has its level files on disk. `mgv`'s command test (graphics card):
  Chapter2 at 8 pixels a tile, every file of two runs equal, the level
  files named and counted as the data says, a layout read back changing
  nothing, `--png-only`'s two files. The viewer was run under Node with a
  stub of the document and of OpenSeadragon on the real `graph.js` of both
  modules (not committed): it builds the sheet and the pages, follows a
  marker and goes back, shows the graph and the list, and works with the
  address refused.

Measured (release, augbench, base game, default scale, JPEG): XP1-Chapter
1: 38 areas drawn in 4.6 s, 84 files, 6.3 MB (sheet.png 1.7 MB); Chapter2:
77 areas in 7.9 s, 172 files, 13 MB (sheet.png 3.6 MB). The prototype's
lossy WebP bundles were 4.1 MB and 8.8 MB. Two runs give the same bytes.

Not checked: no browser is on this machine. The page was not opened in
Firefox, Chromium or Safari; the prototype's file:// run (headless Firefox,
canvas drawer, inline tile sources) is the evidence for those rules, and
the new tile source of our own (large areas) was not run in OpenSeadragon
at all. The phone layout is by the CSS alone.

### 10.29 Locks when asked, built (2026-12-12)

`mgv --lock` is built as §10.15 plans it, on `mg-lock` at the pinned tag
v5.23.0 (a workspace dependency on the same tag as the other toolset
crates). The code is `apps/mgv/src/lock.rs`.

- **Which commands.** The ones that open a GPU device: `render`, `area`,
  `map` (not `map --graph-only`), `turntable`, `clip`, `animate`, `gallery`
  and `sheet`. `area` and `map` did not exist when §10.15 was written. Any
  other command, and any command without `--lock`, takes nothing, and the
  caller's `MOONGLOW_LOCKS_HELD` is not read. The lock is taken in `main`,
  before the command runs, and kept to its end. The GUI never locks.
- **The decision** is a pure function, `plan(flag, device, held)`: the quiet
  lock and the GPU slot are each `order::check`ed under what the caller
  holds; `Held` means nothing is taken. So `quiet` held takes the slot
  only; `quiet,gpu` takes nothing.
- **Taking.** `quiet::share_in` then `slots::take_in` (slot count
  `slots::count()`; `MG_TEST_GPUS` is read by the toolset, not by mgv),
  wait `common::wait_limit()`, waiting lines through `common::say`. A
  refusal, an order error or an unusable lock folder: the message on
  standard error, exit status 75.
- **Differences from §10.15.** None in the API: `share_in`, `take_in`,
  `check`, `held_by_ancestors`, `wait_limit` are as named. Two results of
  `check` follow from the library, not from mgv: a caller that lists `gpu`
  without `quiet` is an order error (a slot is never taken above the quiet
  lock), and a caller's `display` is too (the display comes after the
  quiet lock). Programs mgv starts are not told: no command that takes a
  lock starts one (the engine compiler belongs to `compile`, which takes
  none), and a child inherits the caller's `MOONGLOW_LOCKS_HELD` as it is.
  If a locked command ever starts a program, it must pass `order::told`.
- **Tests.** Unit (`lock.rs`): the plan with no flag, the flag alone, under
  `quiet`, under `quiet,gpu`, a command without a device, an order error,
  and which commands count as devices. Command line
  (`apps/mgv/tests/lock.rs`): the child process gets
  `XDG_STATE_HOME=target/tmp/.../lock/NAME` through `Command::env` (the
  toolset reads the lock folder from it), so the machine's real locks are
  never touched; the test holds the quiet lock alone, or the one slot
  (`MG_TEST_GPUS=1`), `mgv --lock render` with `MOONGLOW_LOCK_WAIT=0`
  exits 75, `mgv render` without the flag and under a caller's lists runs
  on, and a free machine gives its locks back. No test of these opens a
  device: the input is one that is not found, which `render` reports after
  the locks.

### 10.30 Moonglow Toolset 5.24.0 (2026-12-12)

Every toolset crate and egui_dock move from the tag `v5.23.0` to `v5.24.0`
(the orchestrator's order of 12 December). The release changes the
toolset's editor: context menus opened by the keyboard (through a rule in
`mg-uikit`), the conversation editor's Save As, Resize Area, and the area
view's pictures after the game's programs are made. Nothing in the viewer's
code changes. Checked on augbench: the whole suite (release and debug, one
device), the screens, clippy and rustfmt; and `mgv area` (Chapter 2's
`a11_town_farm` and `a08_barracks` with their objects), `mgv render c_wolf`
and `plc_chest1`, and `mgv map --png-only` of Chapter 2 (`sheet.png` and
`graph.json`) give the same bytes at both pins.

### 10.31 Moonglow Toolset 5.25.0 (2026-12-13)

Every toolset crate and egui_dock move from the tag `v5.24.0` to `v5.25.0`
(the orchestrator's order of 13 December). The release changes the
toolset's editor (the track theme color, nested scroll areas) and its
renderer's readings of the client: a custom shader pair's declared uniform
is zero where an MTR leaves it unset once another MTR sets it, the game's
programs leave an MTR's Specularity and Roughness unread, and a DDS under
the rippling procedure is mid-gray at half alpha. Nothing in the viewer's
code changes. Checked on augbench: the whole suite (release and debug, one
device), the screens, clippy and rustfmt; and `mgv area` (Chapter 2's
`a11_town_farm` and `a08_barracks` with their objects), `mgv render c_wolf`
and `plc_chest1`, and `mgv map --png-only` of Chapter 2 (`sheet.png` and
`graph.json`) give the same bytes at both pins: the renderer's changes do
not reach these pictures, and the toolset's own tests cover them. Of the
33 screens, 27 are the same bytes and 6 differ, each the same on a second
run: `light-decompiled` and `light-placeable` take the light theme's white
panels (the toolset's owner's ruling "Crisp's white panels replace the
grays"); in the three gallery screens only the stage differs, the creature
caught later in its animation (1.52 s, not 1.27 s) because the screens
step until the gallery's pictures are made; in `texture` 19 pixels of the
cupboard differ by at most 12 of 255. Repeated captures at 5.26.0 showed
the same variation in `texture` and differences in the gallery animation
at a single tag. See §10.32.

### 10.32 Moonglow Toolset 5.26.0 (2026-12-13)

The Viewer now uses Toolset `v5.26.0` for its crates and the patched
egui_dock. The kit adds `EditorHeader::restore_focus_on_escape` and
`Popover::marked_switch`. The new `WindowState::desktop` field in
egui_dock identifies a surface hosted in a desktop window. The Viewer
uses none of these additions. Its editors still share one `DockArea`
inside the main window [toolset-526].

Only the Toolset source changed in 30 lockfile entries. Running
`cargo update -p mg-core --offline` on a copy of the previous lockfile
also selected `windows-sys` 0.52.0 for six crates. The package names and
versions alone hid the change. We kept the dependency lines restored in
`e3adebd` and checked the full diff with the new tag and commit.
`cargo metadata --locked` accepted the result [viewer-526].

The release and debug suites each passed 229 tests with 19 ignored.
All 14 screen tests passed. Clippy and rustfmt passed. The area, model,
and Chapter 2 map outputs from §10.31 were byte-identical across tags.

Six of 33 screenshots differed across tags. The differences were confined
to the 3D views. Two runs at 5.26.0 also differed in five screenshots.
The same 240 pixels changed in `light-placeable` in both comparisons.
The gallery advances the animation until its thumbnails are ready, so
the capture time can vary. The panels, headers, and popovers stayed in
place.

### 10.33 Moonglow Toolset 5.27.0 (2026-12-14)

The Viewer now uses Toolset `v5.27.0` (commit `8b59a500c`) for its crates
and the patched egui_dock. Between the two tags only `mg-ui` changed in the
Toolset's crates and vendor folders, for the area's sound and music
previews in the Toolset's editor [toolset-527]. The Viewer does not depend
on `mg-ui`, so every crate it builds has the same source at both tags.
Viewer code is unchanged.

The manifest changes only the 19 tags. The lockfile changes only the
Toolset source in 30 entries. It was made from develop's lockfile with the
tag and commit replaced, so the six `windows-sys` choices of §10.32 stay.
`cargo metadata --locked` accepted it.

The release and debug suites each passed 229 tests with 19 ignored, with
the corpus required. All 14 screen tests passed. Clippy and rustfmt passed.
The area, model, and Chapter 2 map outputs of §10.31 were byte-identical
across tags, and across two runs at 5.26.0. Two screen runs at 5.27.0
differed in five of 33 screenshots, the same run-to-run variation as in
§10.32. The screenshots were not compared across tags, because no Viewer
input changed.

### 10.34 Moonglow Toolset 5.28.0 (2026-12-14)

The Viewer now uses Toolset `v5.28.0` (commit `b84577baa`) for its crates
and the patched egui_dock. Of the crates the Viewer builds, `mg-area`,
`mg-edit` and `mg-module` changed. The changes are on the editor's paths:
instance comments kept when the editor applies an edit or remakes an
instance, a check of a new module folder's destination, and sound rows
kept when an area is reshaped [toolset-528]. The public API only gains
additions. The Viewer reads modules and does not call these paths. Viewer
code is unchanged.

The manifest changes only the 19 tags. The lockfile changes only the
Toolset source in 30 entries, from develop's lockfile with the tag and
commit replaced, so the six `windows-sys` choices of §10.32 stay.
`cargo metadata --locked` accepted it.

The release and debug suites each passed 229 tests with 19 ignored, with
the corpus required. All 14 screen tests passed on two runs. Clippy with
warnings denied and rustfmt passed. The area, model, and Chapter 2 map
outputs of §10.31 were byte-identical across tags.

On the first run, six of 33 screenshots differed from 5.27.0.
`m6-d-timeline` and `texture` matched 5.27.0 on the second run.
The seven pixels that differed in `background-popover` matched 5.27.0
when the tests ran again on develop.

The three gallery screenshots differed in the creature's pose, the
timeline slider, and the time readout. The test advances the animation
while it waits for the thumbnails [gallery-528]. For example,
`m6-gallery-panel-models` captured the creature at 0.52 seconds on
5.27.0 and 1.77 seconds on 5.28.0. The thumbnails and panel layout
stayed the same.

### 10.35 Moonglow Toolset 5.29.0 (2026-12-16)

The Viewer now uses Toolset `v5.29.0` (commit `5cfe67403`) for its crates
and the patched egui_dock. Between the two tags only `mg-ui` changed in the
Toolset's crates and vendor folders [toolset-529]. The Viewer does not
depend on `mg-ui`, so every crate it builds has the same source at both
tags. Viewer code is unchanged.

The manifest changes only the 19 tags. The lockfile changes only the
Toolset source in 30 entries, from develop's lockfile with the tag and
commit replaced, so the six `windows-sys` choices of §10.32 stay.
`cargo metadata --locked` accepted it.

The release and debug suites each passed 229 tests with 19 ignored, with
the corpus required. All 14 screen tests passed on two runs. Clippy with
warnings denied and rustfmt passed. The area, model, and Chapter 2 map
outputs of §10.31 were byte-identical across tags.

Four of 33 screenshots differed from 5.28.0, all inside the 3D views.
`m6-d-timeline` and `texture` matched 5.28.0 on the second run.
`background-popover` (7 pixels) and `m6-narrow-1280` (132 pixels) differed
in the same regions and by the same counts as between two runs at 5.26.0.

### 10.36 Moonglow Toolset 5.30.0 (2026-12-16)

The Viewer now uses Toolset `v5.30.0` (commit `5b497355f`) for its crates
and the patched egui_dock. Between the two tags only `mg-ui` changed in the
Toolset's crates and vendor folders [toolset-530]. The Viewer does not
depend on `mg-ui`, so every crate it builds has the same source at both
tags. Viewer code is unchanged.

The manifest changes only the 19 tags. The lockfile changes only the
Toolset source in 30 entries, from develop's lockfile with the tag and
commit replaced, so the six `windows-sys` choices of §10.32 stay.
`cargo metadata --locked` accepted it.

The release and debug suites each passed 229 tests with 19 ignored, with
the corpus required. All 14 screen tests passed on two runs. Clippy with
warnings denied and rustfmt passed. The area, model, and Chapter 2 map
outputs of §10.31 were byte-identical across tags.

Six of 33 screenshots differed from 5.29.0 in one run or both, all inside
the 3D views. Five matched 5.29.0 in the other run. `m6-narrow-1280`
differed in both runs by the same 132 pixels as between two runs at
5.26.0.

### 10.37 Moonglow Toolset 5.31.0 (2026-12-17)

The Viewer now uses Toolset `v5.31.0` (commit `96eff3954`) for its crates
and the patched egui_dock. Between the two tags only `mg-ui` changed in the
Toolset's crates and vendor folders [toolset-531]. The Viewer does not
depend on `mg-ui`, so every crate it builds has the same source at both
tags. Viewer code is unchanged.

The manifest changes only the 19 tags. The lockfile changes only the
Toolset source in 30 entries, from develop's lockfile with the tag and
commit replaced, so the six `windows-sys` choices of §10.32 stay.
`cargo metadata --locked` accepted it.

The release and debug suites each passed 229 tests with 19 ignored, with
the corpus required. All 14 screen tests passed on two runs. Clippy with
warnings denied and rustfmt passed. The area, model, and Chapter 2 map
outputs of §10.31 were byte-identical across tags.

Four of 33 screenshots differed from 5.30.0 in one run or both, all inside
the 3D views. Three matched 5.30.0 in the other run. `background-popover`
differed in both runs, by 7 pixels in one and by 2 pixels of 1 level in
the other, two variations already seen between runs and tags since
§10.32.

### 10.38 The window's graphics adapter (2026-12-19)

The window takes its adapter by the Toolset's shared choice
(`mg_render::backend`, at the pinned v5.31.0), as `mgv` already did through
`Gpu::headless`. Before, egui-wgpu made its instance with every backend and
took wgpu's first adapter. An instance starts each backend it is given, so
OpenGL's driver was loaded on machines that never draw with it, which
crashed the Toolset on a laptop with an AMD and an NVIDIA GPU (its GitHub
issue 69). The code is `mgv-ui/src/graphics.rs`, called from the app's
`main`.

- **Backends.** `instance_backends` gives the platform's (Vulkan on Linux,
  Vulkan and Direct3D 12 on Windows, Metal on macOS). OpenGL is added only
  where those have no hardware adapter. `WGPU_BACKEND` decides over all of
  it, and a value that names no backend counts as not set and is said in
  the Log panel. The options are `dx12::backend_options`.
- **Adapter.** `pick_adapter` on Automatic, among the adapters that can
  draw to the window, by egui's power preference. An AMD GPU on Windows is
  taken through Direct3D 12. egui-wgpu does neither the order nor the
  window check once it is given a selector, so the module does both.
- **Said.** The Log panel names the adapter and why it was taken, and warns
  of a fallback (OpenGL or a software adapter) nobody asked for.
- **Not done.** No setting, and no startup check or record of failed
  backends as the Toolset's window has. The tests' own device stays
  egui_kittest's.

Tests (`graphics::tests`, no GPU but for the last): the backends on each
platform with and without a hardware adapter, what is started to look,
`WGPU_BACKEND`'s values, the parts of the setup that stay, AMD on Windows,
an adapter that cannot draw to the window, no adapter at all, the fallback
warning, and a device opened through egui-wgpu.

Checked on augbench: the release and debug suites (239 passed, 19 ignored,
the corpus required), the screens (14), clippy with warnings denied and
rustfmt. The pictures of §10.31 are byte-identical to develop's. The
device test took Vulkan on Automatic (the instance had Vulkan alone) and
OpenGL with `WGPU_BACKEND=gl`. The screens differ only as they do from one
run to the next (§10.32).

Checked in four native Linux windows on private KWin displays. Both
Wayland and XWayland selected Vulkan on Automatic, and both honored
`WGPU_BACKEND=gl` on the same Radeon RX 6950 XT. All four opened,
reported the backend in the log and closed normally.

The OpenGL window originally failed before drawing the first view.
The renderer reduces the requested four samples to one on this backend.
The overlay pipeline now uses `Gpu::samples(SAMPLES)` too. Reproduced
the attachment mismatch in
`overlays_show_faintly_where_the_scene_hides_them` with OpenGL. The test
now passes on both OpenGL and Vulkan. The backdrop and transparent picture
tests check partial pixel coverage on both. They use the edge of an
opaque panel with multisampling and a half-transparent triangle with
one sample. All 36 stage checks passed with both backends.

The Windows installer now supplies `dxcompiler.dll` beside both programs.
FXC fails on texture reads with derivatives in loops in the game's
`fslit_nm` and `fslit_sm_nm`. DXC can compile those programs. The download
script checks the same archive digest as Toolset 5.33.0. The x64 DLL
matched the one in its Windows package byte for byte. The Viewer ships
the LLVM, MIT and third-party notices with it and omits `dxil.dll`.
Drivers without shader model 6 may need `WGPU_DX12_COMPILER=fxc` or
`WGPU_BACKEND=vulkan`.

The package notice generator also picks up the Lucide, glslang and zstd
licenses from the crates that bundle them. Checked the notices for Linux,
Windows and both macOS architectures. Only the Windows set includes DXC.
The trial AppImage for 0.11.0 missed the uppercase `LICENSES` folders of
`enum-map` and `enum-map-derive`. The generator now reads the names as
written on disk. The three license files from each crate appear in the
notices for all four build targets.

Open:

- Check real windows on Windows and macOS.
- Where a hardware adapter is found but none can draw to the window,
  OpenGL is no longer tried. The error names `WGPU_BACKEND`.
- For the Toolset: the selector for egui-wgpu (the window check, the power
  preference, the filtered index) is written in `apps/moonglow` and again
  here. It belongs in a shared crate.

### 10.39 Moonglow Toolset 5.33.0 (2026-12-20)

The Viewer uses Toolset `v5.33.0` for the 19 tags in its manifest,
including the patched dock. The lockfile changes the source of 30
packages. Cargo tried to change six `windows-sys` selections again
(§10.32). Restored those six lines and checked the complete lockfile
against the previous pin and the published tag. Cargo accepted it with
`--locked`.

The debug and release suites each passed 239 tests with the corpus
required. All 19 cases that normally run by hand passed separately.
These include the game's compiler, the client picture comparison and
the editor timing run. The 36 stage tests passed on OpenGL. Native
Wayland and XWayland windows both took Vulkan on Automatic and OpenGL
when requested. The six model, area and map outputs of §10.31 match
5.31.0 byte for byte.

The two sets of 33 screenshots showed the usual variation in gallery
timing and a repeatable change in `readme-creature`. The new swing of
flexible parts moved the left bound of the posed figure by 0.47 mm.
Frame uses that bound, so even the grid changed slightly. In a separate
comparison, holding the camera at the old bounds confined the difference
to the figure. Omitting only the figure's swing on both tags gave
byte-identical pictures. The Viewer keeps the new motion.
