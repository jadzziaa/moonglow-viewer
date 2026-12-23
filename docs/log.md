# Update log

## 2026-12-23

* [The release list](PLAN.md) adds Viewer 0.11.1 on Toolset 5.33.0.
* [The command line](manual/05-command-line.md) explains how to choose a pose for sheets and galleries and how tile size and labels affect the sheet dimensions.

## 2026-12-20

* [Package checks](PLAN.md) §10.38 record how the license reader handles uppercase folders on Linux.
* [The release list](PLAN.md) adds Viewer 0.11.0 on Toolset 5.33.0.
* The Viewer uses Toolset 5.33.0. [The plan](PLAN.md) §10.39 records the picture comparisons. [The command line](manual/05-command-line.md) explains why the frame rate matters for flexible meshes.
* The Windows installer includes DXC for the game's normal-mapped shaders. [Getting started](manual/01-getting-started.md) and [Troubleshooting](manual/06-troubleshooting.md) cover the graphics and compiler choices. [The plan](PLAN.md) §10.38 records the package checks.

## 2026-12-19

* [3D view](PLAN.md) overlays use the sample count the GPU selected. A native OpenGL window could close at startup when the scene used only one sample. Checked Automatic and forced OpenGL on Wayland and XWayland.
* **Feature**: [The plan](PLAN.md) §10.38 and [Getting started](manual/01-getting-started.md): the window takes its graphics adapter by the Toolset's shared choice. OpenGL is started only where nothing else draws, AMD on Windows goes through Direct3D 12, and `WGPU_BACKEND` decides over both.

## 2026-12-17
* [The plan](PLAN.md) §10.37 records the move to Toolset 5.31.0. Only the Toolset source lines change in the lockfile. Viewer code and output are unchanged.

## 2026-12-16
* [The plan](PLAN.md) §10.36 records the move to Toolset 5.30.0. Only the Toolset source lines change in the lockfile. Viewer code and output are unchanged.
* [The plan](PLAN.md) §10.35 records the move to Toolset 5.29.0. Only the Toolset source lines change in the lockfile. Viewer code and output are unchanged.

## 2026-12-14
* [The plan](PLAN.md) §10.34 records the move to Toolset 5.28.0. The headless area, model, and map outputs matched byte for byte. The gallery captures show different animation times in both the 3D view and the timeline.
* [The plan](PLAN.md) §10.33 records the move to Toolset 5.27.0. Only the Toolset source lines change in the lockfile. Viewer code and output are unchanged.

## 2026-12-13
* **Update**: [The plan](PLAN.md) §8: 0.10.1 on Toolset 5.26.0, after the Toolset moves in §10.31 and §10.32.
* [The plan](PLAN.md) §10.32 records the move to Toolset 5.26.0, the six Windows dependency choices preserved in the lockfile, and the repeated screenshot checks. Viewer code is unchanged.
* **Update**: [The plan](PLAN.md) §10.31: the toolset pin moves from v5.24.0 to v5.25.0 (the editor, and the renderer's readings of MTRs, custom shaders and rippling DDS textures); the viewer's code and its usual pictures are unchanged.

## 2026-12-12
* **Update**: [The plan](PLAN.md) §8: 0.10.0 on toolset 5.24.0, with the module map (`mgv map`, §10.26 to §10.28) and `mgv --lock` (§10.29).
* **Update**: [The plan](PLAN.md) §10.30: the toolset pin moves from v5.23.0 to v5.24.0, releases of the toolset's editor; the viewer's code and pictures are unchanged.
* **Feature**: [The plan](PLAN.md) §10.29 and [the command line](manual/05-command-line.md): `mgv --lock` (the quiet lock shared and a GPU slot for the commands that open a device; exit status 75 where they stay held; `MOONGLOW_LOCK_WAIT`), as §10.15 planned.
* **Update**: [Module map](module-map-proposal.md) §7 and [the plan](PLAN.md) §10.28: MM-12 amended by the owner ("Map pictures: A"): the bundle's area pictures are JPEG at quality 85, the stitched sheet PNG; [the command line](manual/05-command-line.md) says so.
* **Feature**: [The plan](PLAN.md) §10.28 and [the command line](manual/05-command-line.md): the module map's phase M3, `mgv map` writes the web bundle (the sheet of exteriors and a page for each interior, markers by grade that go to the other end, Back, search, a graph view, the links of each area, the view in the address), with OpenSeadragon 6.1.1 vendored; the manual gains the `map` section and `area --map-scale`. The picture format is PNG until MM-12 is ruled.
* **Feature**: [The plan](PLAN.md) §10.27: the module map's phase M2, `mgv map` draws every linked area as a map picture, lays the exteriors out on one sheet (the prototype's layout, the same fits counts and sheet sizes on XP1-Chapter 1 and Chapter2) and writes `sheet.png` with names and lines; the layout file `map.toml`, `--write-layout`, `mgv area --map-scale` public.
* **Feature**: [The plan](PLAN.md) §4 and §10.26: the module map's phase M1, the crate `mgv-map` and `mgv map --graph-only` (the areas and links of a module as `graph.json`, static links by the toolset's `mg_edit::transition`, scripted jumps graded); its counts match the prototype's on two modules of the base game.
* **Update**: [The plan](PLAN.md) §10.25: the toolset pin moves from v5.21.1 to v5.23.0, releases of the toolset's editor; the viewer's code and pictures are unchanged.

## 2026-12-10
* **Update**: [Module map](module-map-proposal.md): the owner ruled option A for each of MM-1 to MM-13 ("MM-1: A, ... MM-13: A"). The proposal is stable. Phase M1 is the next work.
* **Update**: [The plan](PLAN.md) §10.24: `mgv area --map-scale` (hidden), the map picture of [the module map proposal](module-map-proposal.md), and its three requests to the toolset. The proposal gains MM-13 (what is drawn on the stitched PNG) and says more exactly what was checked.
* **Creation**: [Module map](module-map-proposal.md): a proposal for `mgv map`, which stitches a module's exteriors into one sheet and writes a static web viewer where interiors are linked pages. It holds the research (transitions, scripted jumps, Project Zomboid's web maps), the design, the phases, and the decisions MM-1 to MM-12. A prototype is in `tools/module-map-proto/`, with a hidden `mgv area --map-scale`.

## 2026-12-08
* **Update**: [The plan](PLAN.md) §8: 0.9.1, with the framing of `mgv area` and its `--exposure` and `--even-light` (§10.23).
* **Fix**: [The plan](PLAN.md) §10.23 and [the command line](manual/05-command-line.md): `mgv area` frames what the tiles show at any angle (a pitched picture fills the frame, black margin tiles left out); `--exposure` and `--even-light` for review sheets of dark interiors; a door hidden by the near wall explained in the manual.
* **Update**: [The plan](PLAN.md) §8: 0.9.0, with `mgv area`. The toolset pin moves to v5.21.1, a release of fixes only: Paint's Fill, and rippling textures (the game's lava) read from their TGA, which `mgv area` now draws as the game does.

## 2026-12-07
* **Feature**: [The plan](PLAN.md) §10.22 and [the command line](manual/05-command-line.md): `mgv area MODULE AREA`: a module's area, all its tiles, in one picture, drawn by the toolset's area scene (mg-area without its editor); the module and its haks as the game loads them (mg-module); from above or pitched; `--objects`, `--no-fade`, `--night`/`--day`, `--fog`. No toolset change.
* **Update**: [The plan](PLAN.md) §10.22: the toolset pin moves from v5.19.0 to v5.21.0 (the owner's "area: pin 5.21"). Nothing else in the Viewer changes; the pictures are the same but for placeables turned to the client's tenth of a degree.
* **Feature**: [The plan](PLAN.md) §10.21 and [the command line](manual/05-command-line.md): `mgv animate` (V1, for 0.8): one file per animation of a model, an effect's whole sequence, or its emitters, for one model or what `gallery` takes; GIF, WebP and animated PNG built in (the gif and image-webp crates), MP4 and AVI through ffmpeg; `turntable` and `clip` write by the output's extension too.
* **Feature**: [The plan](PLAN.md) §10.20, [the window](manual/02-the-window.md), and [the command line](manual/05-command-line.md): a sky box around the stage (V2, for 0.8): `--sky ROW_OR_MODEL` and `--sky-time`, and the Background popover's Sky row. The sky turns with the camera; a floor in the background's color goes under the horizon to where the sky's fade is whole. No change to the toolset.
* **Feature**: [The plan](PLAN.md) §10.19, [the window](manual/02-the-window.md), and [the command line](manual/05-command-line.md): pictures with transparency (`--transparent`: the coverage from the two drawings as alpha, a glow as opaque as it is bright, the shadow a transparent black) and one-click key colors (green, blue, and magenta, by name to `--background` and as buttons in the Background popover) (V6, for 0.8).
* **Feature**: [The plan](PLAN.md) §10.18, [the window](manual/02-the-window.md), and [the command line](manual/05-command-line.md): a texture behind the model in place of the background color (V3, for 0.8): a texture of the load order or a TGA, DDS, or PNG file, stretched or tiled; `--background-texture` and `--background-fit`, and the Background popover's Texture row. The stage is drawn on black and on mid-gray and put over the texture by its coverage, with no change to the toolset.

## 2026-12-06
* **Fix**: [The plan](PLAN.md) §10.17 and [the command line](manual/05-command-line.md): 0.7.1. `mgv info` no longer lists a supermodel's textures as the model's (the toolset's walk, fixed in Moonglow Toolset 5.19.0, to whose tag the toolset is pinned).

## 2026-12-05
* **Update**: [The plan](PLAN.md) §10.16: the toolset is pinned to its tag v5.18.0, which carries the walk and its API, in place of the pin by path.
* **Update**: [The plan](PLAN.md) §10.16: `mgv info` takes its textures from the toolset's `Gatherer::add_read_model` and `texture_names` (toolset branch `br70-walk-api`), in place of its copy of the walk's node match; the toolset pin moves to that commit, 5b1b287a, by path, to be replaced by the tag that carries it. The output is the same (the parity test over five stock models passes).
* **Update**: [The plan](PLAN.md) §10.16 and [the command line](manual/05-command-line.md): `mgv info` lists textures with the toolset's walk (`mg_preview::files`), as `mg model-files` and the Appearance Gallery list them: supermodels, emitters' chunk models and what materials and TXI files name come with a model, and `standardmaterial` is never listed. The toolset is pinned by path to its unreleased commit b450ef64, to be replaced by the tag that carries it.

## 2026-12-02
* **Update**: [The plan](PLAN.md) §10.15: locks when asked (`mgv --lock`), as ruled, planned until a toolset release carries mg-lock.
* **Update**: [The plan](PLAN.md) §10.14 and [the command line](manual/05-command-line.md): galleries take a list (`list:FILE`): models, blueprints, files and appearance rows, each with an optional box to frame it on; every item's input and camera are in the manifest, and a manifest given as the list draws from its cameras.
* **Update**: [The plan](PLAN.md) §10.13 and [the command line](manual/05-command-line.md): gallery keys follow what a picture draws (a file's textures and supermodels beside it, a creature's parts) and what draws it (the viewer, the toolset, the game's build, the graphics driver); `mgv gallery --verify-cache`; the release names the compiled programs.

## 2026-11-29
* **Correction**: [The plan](PLAN.md) §10.12: the sweep done again at fixed cameras. 171 stock blueprints change visibly, not 76; placeables, doors and appearance rows change too; the rider's shield, the tails and the flails' heads are unexplained until compared with the client.
* **Update**: [The plan](PLAN.md) §10.12: Moonglow Toolset 5.7.0 (the pin, from the toolset's develop); the sweep unchanged.
* **Update**: [The plan](PLAN.md) §10.12: on the toolset after 5.6.0, previews swing by `Composed::swing` (the client's rule), held items' skins are drawn (bowstrings, whip lashes), bows sit in the left hand and crossbows are raised; the sweep again.

## 2026-11-28
* **Update**: [The plan](PLAN.md) §10.12: dangly meshes swing in the model's own space, as the client swings them (Engine's finding): the object moving through the world swings nothing. M5 waits for the toolset's held-item skin fix (the owner's ruling).
* **Update**: [The plan](PLAN.md) §10.12: previews are drawn through the toolset's `Composed`, one actor per composed model, dangly meshes swung by the viewer on its pose until `Composed` swings them (the owner's ruling, "Viewer M5 dangly: c"); a part without the animation plays none and a part with no attach node is not drawn, as the client draws them; the before-and-after sweep of the stock blueprints, and the bowstrings and whip lashes `Composed` hides.
* **Update**: [The plan](PLAN.md) §10.12 and [getting started](manual/01-getting-started.md): Moonglow Toolset 5.6.0 (M5): the stage plays on the toolset's player and effect rules; an effect's model alone plays as one fired at a location.
* **Update**: [Lighting and effects](manual/04-lighting-and-effects.md) and [the command line](manual/05-command-line.md): visual effects take the toolset's rows and hooks (Moonglow Toolset 5.6.0, as the game client showed them): hooks by the target's kind, none drawn where the target lacks its hook, a small target's ground model the medium one, a row with no type a duration effect.
* **Update**: [The plan](PLAN.md) §10.11: inputs with no label are named for egui_kittest 0.37's check; egui_dock is the toolset's patched copy, its separators named.

## 2026-11-27
* **Update**: [The plan](PLAN.md) §10.11: Moonglow Toolset 5.5.0 and egui 0.37; the kept layout is the kit's `DockRecord` (a 0.4 layout moved over once); the panels' ids under egui 0.37; picture failures from the kit.

## 2026-11-26
* **Update**: [The plan](PLAN.md) §10.10 and [the command line](manual/05-command-line.md): pictures are framed on the drawn meshes, particles only where no mesh is drawn, as the toolset frames a preview (the owner's ruling).
* **Update**: [The plan](PLAN.md) §10.10 and [lighting and effects](manual/04-lighting-and-effects.md): a held item's emitters are keyed by its `equip` animation as it ends, so a held torch burns (it showed no flame).
* **Update**: [The plan](PLAN.md) §10.10 and [lighting and effects](manual/04-lighting-and-effects.md): the stage plays a preview's overlay (a torch-bearer's raised arm, worn parts with it) and casts its items' Light property, as the toolset's previews do (the owner's ruling).
* **Update**: [The plan](PLAN.md) §10.7 and §10.10: the diagnostics strip's error and warning counts are its header's badges (the kit's `PanelHeader::badge`), after the title, as the owner ruled.
* **Update**: [The plan](PLAN.md) §10.7 to §10.10: the viewer moved onto Moonglow Toolset 5.4.0's kit parts where nothing a user sees changes: the gallery's picture cache is the kit's `PaintedPictures`, the drop preview `stack::paint_drop_preview`, the document tab's close button `shell::doc_tab_close`; the docks' stacking and drop targets, the kept layout and the diagnostics' badges stay the viewer's, with the reasons and each kit gap's state.
* **Update**: [The plan](PLAN.md) §10.10: the toolset's pin is v5.4.0; the preview's torch overlay and item lights are not used yet.
* **Update**: [The plan](PLAN.md) §10.9: moving panels between docks is kept, as the owner ruled.

## 2026-11-25
* **Update**: [The plan](PLAN.md) §10.9: the Right Dock's 352 is ruled (the boards); moving panels between docks awaits the owner's ruling.
* **Update**: [The window](manual/02-the-window.md) and [the plan](PLAN.md) §10.9 (and §10.7's list of what was left): the rest of the redesign (M6 part D): the Timeline's transport row over a full-width scrub bar with a seconds ruler; the Texture's header (channels, Mip, Zoom) and caption line; the Inspector's Creature grid and PLT colors two pairs a row, each color a swatch and a combo opening the palette's 176 colors; panels dragged between the Left, Right and Bottom Docks (or moved by a header's menu); the layout kept between runs, an old or unreadable one opening as the default; the Right Dock opens 352 wide (the viewer boards') so the Creature grid stands two pairs a row.
* **Update**: [The window](manual/02-the-window.md) and [the plan](PLAN.md) §10.8: a model picture with nothing drawn says No picture ("nothing to draw"); the Gallery tab's header puts the slider and count on a row of their own when narrow, never over Find.
* **Update**: [The window](manual/02-the-window.md) and [the plan](PLAN.md) §10.8: a click in a gallery shows the resource as in the list, the arrows step and show; the hints read Click Show and the arrows.
* **Update**: [The window](manual/02-the-window.md), [getting started](manual/01-getting-started.md) and [the plan](PLAN.md) §10.8: Gallery mode (M6 part C): Resources as a List or a Gallery of pictures (the kit's cells and size slider, kept between runs), the creatures' gallery too, a click choosing, a double-click or Enter opening, the arrows moving; Open as Tab puts the gallery in the editor area beside the 3D View; pictures made a few a frame on the window's GPU as `mgv gallery` makes them, textures as themselves, made again after a reload.
* **Update**: [The plan](PLAN.md) §10.7: the Status Bar yields in the toolset's order (the Log's last line to its cap, 96 beside the 3D View and 160 beside Texture and ASCII, before the hints; the hints drop whole; the line is cut to 48, then goes); Effects rows stay on one line, cut short.
* **Update**: [The window](manual/02-the-window.md) and [the plan](PLAN.md) §10.7: the window opens at 1440 by 900 (the owner's ruling, "Viewer width: keep"), its Left Dock folded below 1500 as the toolset's.
* **Update**: [The window](manual/02-the-window.md), [editing models](manual/03-editing-models.md), [lighting and effects](manual/04-lighting-and-effects.md) and [the plan](PLAN.md) §10.7: the 5.x shell (M6 part B): the Top Bar with Open, Save, Decompile, Compile and Compile and View; the Left Dock (Resources, Outliner), Right Dock (Inspector, Lighting) and Bottom Dock (Timeline, Effects, Log), folding in small windows and in two columns from 2560; the 3D View's header with the Overlays popover; the ASCII editor's header, modified dot and diagnostics strip with its counts; the Status Bar with the panel's hints as key caps.
* **Update**: [The window](manual/02-the-window.md), [lighting and effects](manual/04-lighting-and-effects.md) and [the plan](PLAN.md) §10.6: the viewer takes the toolset's 5.x look from `mg-uikit` (theme, fonts, tokens, form helpers; View › Theme, dark or light, kept between runs); the panels Nodes and Animation are now **Outliner** and **Timeline**, and the View menu reads Grid, Axes, Model lights, Game shaders, Shadow (M6 part A).
* **Update**: [The plan](PLAN.md) §10.5: the toolset's pin is v5.3.0, nothing changed in the viewer; GPU suites run with `MG_TEST_GPUS=1`.

## 2026-11-16
* **Update**: [The plan](PLAN.md) §10.4: a worn part's mesh that names its own material or plain texture keeps it (TDoD's head 253 wore its cap drawn in the head's PLT); the viewer's workaround and the change proposed for the toolset's `mg-preview`.

## 2026-11-07
* **Update**: [The command line](manual/05-command-line.md) and [the plan](PLAN.md) §10.3: `mgv clip`, a model and its visual effects as a clip from one camera, with each effect's facts as JSON; [effects](manual/04-lighting-and-effects.md): an instant effect plays once and is gone, and a creature blueprint's effects take its size; the toolset's pin is v3.14.0.

## 2026-11-02
* **Update**: [The window](manual/02-the-window.md) and [the plan](PLAN.md) §10.2: the Shadow switch, the model's shadow on an unseen ground, as the toolset's model viewer has it.
* **Update**: [The plan](PLAN.md) §10.2: the pin is Moonglow Toolset v3.4.0; no shadows drawn; the viewer draws through the framebuffer copies (shiny water by the game's `fswater`, soft particles); what the renderer's changes since 2.8.0 change in the pictures.

## 2026-10-27
* **Update**: [The plan](PLAN.md) §10.2: the pin is Moonglow Toolset v2.8.0; nothing in the viewer needed changing.

## 2026-10-21
* **Update**: [The plan](PLAN.md) §10.2 and §1.1: Moonglow Toolset 2.0 and the game's own shaders, on by default with a switch, compiled in the window while it draws and waited for in pictures, kept in a cache folder, failures said; nwnmdlcomp's decompile back end writes self-illumination in both spellings. [The window](manual/02-the-window.md) (Shaders), [the command line](manual/05-command-line.md) (`--no-game-shaders`) and [troubleshooting](manual/06-troubleshooting.md) say so.

## 2026-10-14
* **Update**: A part a creature wears (a robe, a cloak) plays its wearer's animation at the wearer's size (its skeleton's `setanimationscale`), as the toolset's previews and the game place it: on a dwarf, a gnome or a halfling a robe stood at a human's height, over the head, the feet below its hem (reported by the Domains of Dread session; `mgv-stage`'s `Actor::sample_worn`, held by `a_robe_is_worn_at_its_wearer_s_size`).

## 2026-10-09
* **Update**: [The plan](PLAN.md) §10.1: the toolset took the compiler, the writers, the lint and the outline into `mg-mdl` (its v1.20.5) and binds animations by part number; the viewer is pinned to v1.20.5, its copies are gone, and `mgv-mdl` keeps the external back ends and the tests against nwnmdlcomp, the game's compiler and the client.

## 2026-10-07
* **Update**: [The plan](PLAN.md) §10.1 proposes to the toolset what Phase 9 made: the binary writer, the compiler, the ASCII writer and the lint for `mg-mdl`; what the game client showed against its model notes (animations bound by part number, bounds, skins of more than 18 bones); what that means for `mg-render`'s binding by name; and the window widgets exported.
* **Update**: [The plan](PLAN.md), Phase 9 is done: the native compiler is the default (stage D); [editing models](manual/03-editing-models.md) and [the command line](manual/05-command-line.md) put it first.
* **Update**: [The plan](PLAN.md), Phase 9: stage C is done, skins in the native compiler (up to 64 bones), with what it was checked against; the manual's compiling notes say so.
* **Update**: [The plan](PLAN.md), Phase 9: stage B is done, the native compiler for everything but skin meshes, with what it was checked against; [editing models](manual/03-editing-models.md) and [the command line](manual/05-command-line.md) describe it.
* **Update**: [The plan](PLAN.md), Phase 9: the decompiler writes nodes in the order of their part numbers, so a model without a supermodel keeps them when compiled again; [editing models](manual/03-editing-models.md) says so.
* **Update**: [The plan](PLAN.md), Phase 9: stage A is done (the game client draws models the writer wrote as it draws the originals), and the client showed that the game binds a supermodel's animations by part number, with what follows for compiling a model again.
* **Update**: [The plan](PLAN.md), Phase 9: the binary writer of stage A is in and what measuring it against the game's files showed (mesh boxes hold the origin, part numbers are the file's order, the game ignores function pointers); the open question is now how the game binds a supermodel's animations.
* **Update**: [The plan](PLAN.md) scopes Phase 9, the native model compiler: why (the last use of nwnmdlcomp, which keeps creatures off macOS and at 17 bones a skin), what exists, what is missing, the open questions and four stages with what shows each is done.
* **Update**: [The command line](manual/05-command-line.md) describes `mgv sheet` (contact sheets), `--casters` (shadow casters in place of the visible meshes), `lint --strict` and how pictures are framed; [the window](manual/02-the-window.md) lists the Shadow casters overlay.
* **Update**: Before the repository went public: [the plan](PLAN.md) and the packaging notes no longer describe a private toolset repository (it is public; no token is needed), and nwnmdlcomp is looked for only in `NWN_TOOLS_BIN` and on `PATH` ([editing models](manual/03-editing-models.md)). The README has pictures, in `docs/images/`.
* **Update**: [The plan](PLAN.md) §10 records the move to Moonglow Toolset 1.16.1 (its renderer changes, and the window's labels and headings styled as the toolset's) and the phase table names it for the next release. [The window](manual/02-the-window.md) describes the Inspector's PLT colors and their palettes; [the command line](manual/05-command-line.md) describes `--plt-colors`.

## 2026-10-04
* **Update**: Made `docs/` an Open Knowledge Format (OKF v0.2) bundle: frontmatter on [the plan](PLAN.md) and on every chapter of [the manual](manual/README.md), index files and this log. No content changed. The program's manual reader (`crates/mgv-ui/src/manual.rs`) now skips a chapter's frontmatter.
