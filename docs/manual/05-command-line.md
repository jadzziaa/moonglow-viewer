---
type: Manual Page
title: The command line
description: The mgv command-line tool - pictures, turntables, moving pictures of animations, whole areas, galleries, model information, decompiling, compiling and linting without a window.
tags: [manual, command-line, mgv]
generated: { by: codex/gpt-6.3-astra, at: 2026-12-23T08:15:06Z }
verified:
  - { by: codex/gpt-6.3-astra, at: 2026-12-23T08:18:22Z }
---

# The command line

`mgv` does without a window what the viewer does: pictures, galleries,
decompiling, compiling and checking. It needs a graphics card for
pictures, but no display. (In the AppImage: `./MoonglowViewer.AppImage mgv
…`, or through a link to the AppImage named `mgv`; on macOS: `"Moonglow
Viewer.app/Contents/MacOS/mgv"`.)

Inputs are files or the game's resources: `plc_a01`, `nw_chicken.utc`,
`appearance:6` (a creature by `appearance.2da` row).

```sh
mgv render plc_a01 -o chest.png --size 1024x1024 --time 1.5
mgv render appearance:6 --vfx 4 --light env:0:night -o warded.png
mgv render c_ghast --background-texture c_ghoul --background-fit tile -o ghast.png
mgv render plc_campfr --time 2 --transparent -o campfire.png   # a PNG with transparency
mgv render c_ghast --sky grass_clear --pitch 5 -o ghast-sky.png     # a sky around the model
mgv turntable c_golemerald --frames 48 -o golem.png      # an animated PNG
mgv clip nw_bandit001.utc --vfx 22 --duration 2 --fps 12 --frames fireball/ -o fireball.png
mgv animate c_ghast -o ghast/ --size 256x256                # a GIF of each animation
mgv animate c_ghast --anim "walk,ca1slash*" --format webp -o ghast/
mgv animate c_ghast --vfx 4 --format mp4 -o fx/            # the effect's whole sequence (ffmpeg)
mgv animate list:creatures.txt --format gif -o anims/      # many models
mgv area Chapter1.nwm prisonmainfloor -o prison.png       # an area's tiles from above
mgv area mymodule/ m1_inn --objects --pitch 55 --yaw -60  # pitched, with its doors and placeables
mgv map mymodule/ -o map/                                 # the module's map: a web bundle
mgv gallery placeables -o gallery/ --size 256x256
mgv gallery "c_*" -o creatures/
mgv sheet build/ plc_a01 "c_drg*" -o sheet.png --columns 5 # one picture, a tile each
mgv sheet t_door01 --anim opening1 --time 0.5 -o door.png # halfway through opening
mgv info c_wererat                                        # JSON
mgv decompile c_golemerald -o ascii/
mgv compile ascii/c_golemerald.mdl                        # in process: no game, no window
mgv compile ascii/plc_a01.mdl --with engine              # the game's own compiler
mgv lint mymodel.mdl --notes
```

- **Pictures** (`render`, `turntable`): `--anim` and `--time` choose the
  moment (emitters and animations run up to it, the same each time),
  `--view`, `--yaw`, `--pitch` and `--zoom` the camera (`--view` from
  the model's front: creatures face +Y, placeables −Y; `--yaw` in degrees
  from +X whatever the model, 90 from +Y, -90 from −Y), `--light` the
  lighting (`studio`, or `env:ROW` / `env:ROW:night`), `--key-light`
  a light at the camera (0 to 1; about 0.3 is as strong as the studio
  sun) so the sides in view are lit whatever the sun's direction, `--fog`,
  `--vfx ROW` (repeatable) visual effects, `--plt-colors` the colors of a
  model on its own that wears PLT textures (a body part, an animation
  base): `metal1=40,leather1=12` (layers skin, hair, metal1, metal2,
  cloth1, cloth2, leather1, leather2, tattoo1, tattoo2; palette rows 0 to
  175; the rest 0) or ten rows in that order. Creatures and blueprints
  keep their own colors. `--background` sets the background's color
  (R,G,B, each 0 to 1), or a key color by its name: `green`, `blue`, or
  `magenta` (pure, to cut the model out by color in another program).
  `--transparent` writes a PNG with transparency: nothing is behind the
  model. Its smooth edges and see-through parts are partly transparent,
  and the shadow on the ground is a transparent black. Light that an
  effect adds where nothing covers (a fire's glow in the air) is as
  opaque as it is bright: over black it looks as the viewer draws it, and
  over another color its light covers that color instead of adding to
  it. A picture with transparency is drawn twice, so it takes twice as
  long. Turntables, clips, galleries, and sheets take it too (a sheet's
  name strips stay opaque). `--background-texture` shows a picture behind
  the model in place of the color: a texture of the game or a hak by its
  name (`c_ghoul`), or a TGA, DDS, or PNG file. By default the picture
  is stretched over the whole picture (`--background-fit stretch`).
  `--background-fit tile` repeats it at its own size from the top-left
  corner. The model's smooth edges, its see-through parts, and the light
  that its effects add show over the texture as they show over a color.
  A picture with a background texture is drawn twice, so it takes twice
  as long. `--transparent` and `--background-texture` do not go
  together. `--sky` puts a sky box around the model, as the game puts
  one around an area: a row of skyboxes.2da by its number (`1`) or its
  label (`grass_clear`, in any case), or a model by its name
  (`skyn_001`). `--sky-time dawn|day|dusk|night` chooses the model of a
  row for that time of day (`day` by default). The sky turns with the
  camera, so a turntable shows it go around. Under the horizon, the
  picture shows the background's color, and the sky's horizon fades
  into it. `--sky` does not go with `--transparent` or
  `--background-texture`, because the sky covers the background. If the
  row has no model or the model is not in the load order, `mgv` says so
  and stops. `--casters` shows a model's shadow casters (the
  meshes with `render 0` and `shadow 1`) in blue in place of its visible
  meshes. Pictures are drawn with the game's own shaders, as in the
  window (each compiled once, then kept in the cache folder; one that does
  not compile is drawn with Moonglow's own shader and named on standard
  error); `--no-game-shaders` draws with Moonglow's own only. A picture
  is framed as close as shows all of the model's meshes from its angle,
  as the toolset frames a preview: particles count only for an effect
  made of particles alone, so a brazier's flame or a torch's smoke can
  rise past the picture's top. A turntable is framed from far enough for
  every side. These apply to galleries and sheets too, and to Frame in
  the window.
- **Clips** (`clip`): a model and its visual effects (`--vfx`, repeatable)
  as they play, from `--time` for `--duration` seconds at `--fps` frames a
  second (frame *i* is the moment `time + i / fps`), all from one camera
  that never moves: `--frame clip` (the default) fits it to everything
  shown over the whole clip, the effects' models and particles wherever
  they go; `--frame model` to the model alone. `--view`, `--yaw`,
  `--pitch` and `--zoom` turn and move it as for pictures. It writes an
  animated PNG (`-o`, default `NAME.png`) and, with `--frames DIR`, each
  frame as `NAME_0000.png`… (only the frames, without `-o`). `--json`
  prints what it wrote, the camera, and for each effect: its type
  (`F` instant, `D` duration, `P` projectile, `B` beam; a row with none
  is a duration effect, as the game keeps it), whether it `loops` (a
  duration effect lasts and loops; the others play once), its models and their `impact`, `duration` and `cessation` lengths
  in seconds, the sounds it names (`SoundImpact`, `SoundDuration`,
  `SoundCessastion`) and its programmed effects (`progfx.2da` rows with
  their type, and the sounds type 11 names), which the viewer does not
  draw. A projectile or a beam is drawn where the row's models attach to
  the model, not in flight.
- **Moving picture formats** (`turntable`, `clip`, `animate`): the
  extension of the file gives the format. `.png` is an animated PNG,
  `.gif` a GIF, and `.webp` an animated WebP (lossless). These three
  need nothing more, and the same command gives the same bytes. `.mp4`
  (H.264) and `.avi` (Motion JPEG) need ffmpeg. If ffmpeg is not
  installed, `mgv` says so before it draws a frame. MP4 and AVI keep no
  transparency, so `--transparent` does not go with them. A GIF pixel is
  transparent or opaque: a pixel that is less than half covered becomes
  transparent. An MP4 or AVI of an odd width or height gets one more
  column or row of black.
- **Moving pictures of animations** (`animate`): one file for each
  animation of a model, its own and its supermodels', in the folder of
  `-o` (by default, the current folder), named `NAME_ANIMATION.gif`.
  `--format` gives the format (`gif` by default, or `webp`, `png`,
  `mp4`, `avi`). `--anim` takes names or patterns, separated by commas
  (`walk,ca1slash*`), and only those are drawn. Each file lasts the
  length of its animation, from its start, at `--fps` frames a second.
  Each animation starts on a fresh stage. To compare frame *i* with a
  still, use `mgv render --anim ANIMATION` with the same `--fps` and set
  `--time` to *i* divided by the frame rate. Flexible parts such as hair
  advance once per frame, so changing the frame rate can change their
  swing even at the same time in the animation. With
  `--vfx`, `animate` writes one file, `NAME_vfxROW.gif`: the effects'
  whole sequence (what each effect model plays once, then one time what
  it loops), as long as the longest. A model with emitters gets files
  that last at least as long as its particles live (their longest
  `lifeExp`). The emitters run that long before the first frame, so the
  first frame is not empty, in whole loops of the animation, so that the
  animation starts at its start. A model with emitters and no
  animations gets one file, `NAME.gif`, made the same way. The camera
  does not move in a file: `--frame` fits it as for clips, for each file.
  The source can be one model, blueprint, file, or `appearance:ROW`, or
  many: anything that `gallery` takes (a name pattern, `2da:`, `hak:`,
  `folder:`, `list:`, or a gallery's `manifest.json`, with its
  cameras). `--limit` takes only the first items. If an item fails,
  `mgv` says why and continues with the others. At the end, it fails
  if an item failed. `--json` prints each file with its input, its
  animation, its seconds, and its frames, and the inputs that failed.
- **Areas** (`area MODULE AREA`): all the tiles of a module's area in
  one picture, drawn as Moonglow Toolset's area view draws them. The
  tiles are the tileset's models at their places, turns, and heights.
  The area's sun or moon, its tile lights, and the tiles' emitters light
  the picture. MODULE is a `.mod` or `.nwm` file, a module folder, or a
  nasher project (its folder or its `nasher.cfg`). The module's haks are
  read in the order of its hak list, from the game's hak folders (the
  user folder's `hak/`), as the game reads them. A hak that is not found
  is said, and the area is drawn without it. `--hak` and `--folder` go
  above all of it. AREA is the area's resource name (`m1_inn`), not its
  name in the toolset. By default the camera looks straight down
  (`--pitch 90`) with north at the top (`--yaw -90`); `--pitch 55` is the
  toolset's view of a new area. `--zoom` and `--size` (1024x1024 by default) are as for `render`. The camera
  frames what the tiles show from its angle, so a pitched picture is
  filled as a model's is: tiles drawn black, as the margins of
  interiors often are, are left out of the framing, and `--objects` does
  not move the camera. `--objects` draws the placed creatures,
  doors, placeables, and items (never the markers of waypoints,
  triggers, sounds, encounters, and stores). The parts of tiles that fade
  in the game when the camera is behind them (roofs, vaults, timbers, and
  upper walls) are left out, as the toolset's Fade Geometry leaves them
  out, so the picture shows inside. The black caps and strips that the
  game puts on the cut walls stay. `--no-fade` keeps the fading parts.
  `--night` or `--day` chooses the time of day (by default, what the
  area shows first). `--fog` adds the area's fog, `--time` runs the
  tiles' animations, `--key-light` adds a light at the camera, and
  `--background` sets the color around the area (by default, the
  area's own). For review sheets of dark interiors, `--exposure STOPS`
  makes the picture brighter (`1` doubles the light, `-1` halves it;
  `0`, the default, is true to the game), and `--even-light` lights the
  area with an even working light in place of its own, as the toolset's
  area view does with its lighting off: hard shadows go, dark textures
  stay dark. A door in a wall that faces away from the camera is hidden
  by that wall, and from straight above a door shows only its edge: to
  see a door in the south wall, look from the north (`--yaw 90`). The game's shaders draw, as for `render`
  (`--no-game-shaders` for Moonglow's own). `--map-scale PIXELS` (4 to
  512) makes a map picture, the kind `map` draws: exactly the area's grid,
  Width by Height tiles, straight down with north up, that many pixels a
  tile, so that a point of the area is a known pixel: meters (X, Y) in an
  area Height tiles high are at pixel (X / 10 × PIXELS, (Height − Y / 10) ×
  PIXELS). The camera is far away behind a narrow lens, because the
  renderer has no orthographic camera: a wall at the edge of a large area
  leans a few centimeters. `--size`, `--yaw`, `--pitch` and `--zoom` do
  not count with it.
- **Maps** (`map MODULE -o DIR`): how a module's areas link, as a web page
  that opens from the folder. It reads the module as `area` does (the
  module, its haks, the game), draws a picture of every area that has a
  link, lays the exteriors out on one sheet, and writes:

  ```
  DIR/index.html            the page (open this one)
  viewer.js, viewer.css     its viewer, the same for every module
  openseadragon.min.js      OpenSeadragon 6.1.1 (BSD-3-Clause), with
  openseadragon-LICENSE.txt   its license
  graph.js, graph.json      the areas, links, layout and pictures (the
                            same data; the page reads graph.js)
  sheet.png                 the exteriors stitched into one picture
  a/RESREF.jpg              an area's picture; RESREF.2.jpg and RESREF.4.jpg
                            are the half and quarter size
  ```

  A picture with a side over 4096 pixels is cut into tiles of 512 pixels
  (`a/RESREF/STEP/COLUMN_ROW.jpg`, one folder for each level). The area
  pictures are JPEG (quality 85); the stitched sheet is PNG. At the
  default scale XP1-Chapter 1's bundle is 6.3 MB and Chapter2's 13 MB.
  **Opening it.** Open `index.html` in a browser from the folder (`file://`
  works: the page reads its data as a script, fetches nothing and needs
  no network), or put the folder on any static web host. The page shows
  the sheet of exteriors with each area's name and a marker on each door,
  trigger, or scripted way. A click on a marker goes to the other end (the
  other exterior on the sheet, or the interior's page), where the arrival
  point flashes and a line says where you came from; `←` goes back.
  `Graph` shows every area as a node with the number of links on each line.
  The search box finds an area by name, tag, or resource name. Under an
  area is the list of its ways out and back, and the ways that lead
  nowhere the map knows. The address holds the view (`#a=RESREF`,
  `#graph`), so a link opens one area, and the browser's Back works; where
  a host does not allow that address (a plain `#RESREF` is tried next),
  the page keeps its own history. Phones: pinch and drag; the controls are
  large.
  **Which areas are drawn where.** The exteriors (the areas without the
  Interior flag) lie on one sheet, each at the place its edge doors imply:
  a door within one tile and a half of an area's edge says that the area
  it leads to lies on that side. The game gives no coordinates, and in
  real modules these hints contradict each other (4 of the 10 lines in
  XP1-Chapter 1 and 16 of 27 in Chapter2 fit): the map draws what it can
  and draws the lines that do not fit dashed. Every other area is a page of
  its own. An area no link leads from or to is not drawn (the search says
  so). `--scale PIXELS` (default 64, or the layout file's) is the pixels a
  tile of the exteriors; a page is drawn up to a half larger. `sheet.png`
  is at half of it, lowered where a side would pass 16,384 pixels (said on
  standard error). `--plain` leaves the names and lines off `sheet.png`.
  `--no-objects` leaves the placed creatures, doors, placeables, and items
  out of the pictures, `--night` draws the areas at night. Exteriors are
  drawn with their roofs and by their own light, interiors opened (as
  `area` leaves out the fading parts) and 1.5 stops brighter.
  `--png-only` writes `sheet.png` and `graph.json` and no page or area
  pictures (the areas are still drawn, to make the sheet). `--graph-only`
  writes `graph.json` and stops: no graphics card needed. `--json` prints
  what was written, the counts, and the sheet. The same module gives the
  same bytes. A failed area is said, and the command fails at the end.
  **The layout file** `map.toml` (found beside the module, or inside a
  module folder; `--layout FILE` names another) overrides the layout.
  `--write-layout` writes the layout the command made, for you to edit,
  into the output folder (not over the file it read):

  ```toml
  scale = 64

  [areas.m1_town]
  at = [12, 3]          # west and north edges, tiles from the sheet's
  [areas.m1_cellar]
  sheet = true          # on the sheet, not a page (an interior)
  at = [20, 3]
  [areas.m1_test_area]
  skip = true           # not in the map

  [[links]]
  from = "m1_town:ToVault"   # AREA:TAG at each end
  to = "m1_vault:FromTown"
  ```

  A line of the file that is wrong is an error with its line number. An
  area given `at` stays there and the others do not move for it; `at` is
  0 to 16384 tiles. A skipped area's links leave the map.
  **How sure a link is** (the marker): *static*: the door or trigger's
  `LinkedTo` leads where the game takes it (a door by its tag, else a
  waypoint; among several of one tag, the one loaded last): full color,
  yellow to an exterior, blue to an interior's page, gray inside the
  area. *Dangling*: `LinkedTo` names a tag nothing has: red with a cross.
  *Guessed*: the object has no `LinkedTo` and a script of the module
  jumps (`JumpToObject`, `JumpToLocation`, `ActionJumpToObject`,
  `ActionJumpToLocation`, `StartNewModule`); the script's text names
  objects in one area (hatched). *Unknown*: a script
  jumps and its text does not say where, or the jump leaves the module:
  red with a question mark, and the list under the area names the
  script. *Manual*: the layout file says it (violet). **What the scan
  cannot see**: only doors, triggers, and placeables are read. A creature,
  an area or module event, an item, a spell, a conversation, or a
  plugin that moves the player is not a link here. Scripts of the game
  itself are generic and not read. A jump in an include or a conversation, a choice between two tags,
  and a target built at run time (a tag joined from variables) are out of
  its reach: such a way is *unknown*, or missing. A manual link at a tag the module
  does not have is placed in the middle of its area.
- **Galleries** (`gallery`): a name pattern (`plc_*`), a 2DA
  (`placeables`, `appearance`, `visualeffects`, `doors`), a hak, module or
  ERF, a folder, or a list (`list:FILE`). A list names an item a line, as
  `mgv render` takes it (a model, a blueprint such as `nw_chicken.utc`, a
  file, `appearance:ROW`), optionally followed by a box to frame it on
  (six numbers, meters: `plc_a01 -1 -1 0 1 1 2`): the same box, the same
  camera whatever is drawn. A list can also be an earlier gallery's
  `manifest.json`: its items are drawn again from that gallery's cameras,
  so two builds or two load orders compare picture for picture. Writes
  `images/`, `index.html` (a page to browse and search them) and
  `manifest.json` (each item's input, camera, model, classification,
  nodes, faces, animations and bounds). Running it again redraws only what
  changed: the model and its supermodels and textures (a file's, those
  beside it first; a creature's, every part's), the picture's settings,
  or what draws them (the viewer's and the toolset's builds, the game's
  build, the graphics driver). `--full` redraws everything;
  `--verify-cache` draws the pictures it would keep again and fails,
  naming them, where one comes out different (the new picture is kept).
- **Contact sheets** (`sheet`) put model files, folders of them, resource
  names, or anything a gallery takes into one PNG. `--size` sets the
  picture size **per tile** (320x320 by default). With `--columns 7` and
  `--size 400x520`, a full row is 2800 pixels wide. The strip under each
  picture adds height and shows the name, width, depth and height in
  meters. `--no-labels` omits the strip.
- **Poses in sheets and galleries** follow the same rules as `render`.
  `--anim` selects one animation by name for each model and `--time`
  selects the moment in seconds. Without `--anim`, each model plays its
  default. If a model lacks the requested animation, `mgv` reports the
  error for that item and continues with the others. A failed item keeps
  its tile on a sheet, with the reason in the label.
- **Facts** (`info`): a model's nodes, faces, animations and textures as
  JSON. The textures are those the game loads to draw it, as Moonglow
  Toolset lists them (`mg model-files`, the Appearance Gallery): with
  the models its emitters throw and what its materials and TXI files
  name. A supermodel's textures are not listed: the game takes a
  supermodel's animations and skeleton, and draws none of its meshes.
  `standardmaterial` is never listed.
  `missing_textures` names those with no material, image, PLT or TXI
  anywhere in the load order.
- **Compiling** (`compile`): in process by the viewer's own compiler
  (`--with native`, the default): no game and no window, every kind of
  model, skin meshes with up to 64 bones included. It keeps the part
  numbers of the compiled model of the same name, and says what it left
  out by `file:line`. `--with engine` runs the game's compiler instead,
  `--with nwnmdlcomp` that program.
- **Checking** (`lint`): problems by `file:line`. It fails when it finds
  errors; `--strict` fails on warnings too, for build pipelines.
- **Everywhere**: `--root` (the game folder), `--hak` and `--folder`
  (more resources), `--no-user-dir` (leave your override out), `--no-game`.
- **Locks** (`--lock`): for a command that opens a graphics card device
  (`render`, `area`, `map`, `turntable`, `clip`, `animate`, `gallery`,
  `sheet`; `map --graph-only` opens none), the flag takes the machine's
  quiet lock shared and then one GPU slot, and keeps them until the command
  ends. It is for scripts and test runs that share the machine with others.
  Without the flag `mgv` takes nothing, and the window never locks. It
  waits up to 30 minutes, or `MOONGLOW_LOCK_WAIT` seconds (0 refuses at
  once), and says so on standard error. If the locks stay held, or the
  caller holds locks in the wrong order, it says why and exits with status
  75 without running. A caller that holds the quiet lock or a slot says so
  in `MOONGLOW_LOCKS_HELD`; `mgv` does not take those again. The number of
  slots is `MG_TEST_GPUS` (default 4), and the folder is under
  `XDG_STATE_HOME` (else `~/.local/state`).
