---
type: Proposal
title: 'Module map: a stitched sheet of exteriors and a web viewer of linked areas'
description: Proposal for `mgv map` - how a module's areas link, a sheet of its exteriors stitched from area renders, a static web bundle with linked interior pages in the style of Project Zomboid's web maps, a working prototype, the phases, and the decisions for the owner (MM-1 to MM-13).
tags: [proposal, areas, map, web, command-line]
status: stable
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-12T08:45:57Z }
stale_after: 2027-03-01T00:00:00Z
sources:
  - id: owner
    resource: human:august
    title: The owner's request for an assembled module map (2026-12-10)
  - id: transition-rs
    resource: https://github.com/jadzziaa/moonglow-toolset/blob/v5.21.1/crates/mg-edit/src/transition.rs
    title: 'Moonglow Toolset 5.21.1: mg_edit::transition (what a LinkedTo leads to, the game''s pick among objects of one tag; Aurora measured on 2026-11-12)'
  - id: wiki-shader
    resource: https://nwn.wiki/spaces/NWN1/pages/14614573/Shader+Engine+Support
    title: 'nwn.wiki: Shader Engine Support (areaFlags: 1 interior, 2 underground, 4 natural)'
  - id: wiki-transitions
    resource: https://nwn.wiki/spaces/NWN1/pages/38176214/Area+Transitions
    title: 'nwn.wiki: Area Transitions (nw_g0_transition, x3_g0_transition, the click scripts)'
    last_modified: 2021-10-25T02:16:24Z
  - id: wiki-area
    resource: https://nwn.wiki/spaces/NWN1/pages/38174902/Area
    title: 'nwn.wiki: Area (sizes 2x2 to 32x32)'
  - id: pzmap2dzi
    resource: https://github.com/cff29546/pzmap2dzi
    title: 'pzmap2dzi: README, docs/designs/engine.md, docs/render_performance.md, docs/user_manual_web_viewer.md, html/pzmap.html, html/pzmap.js (read 2026-12-10)'
  - id: osd
    resource: https://openseadragon.github.io/
    title: 'OpenSeadragon 6.1.1: the examples tilesource-dzi, tilesource-image, ui-overlays, multi-image (read 2026-12-10)'
  - id: canvas-ios
    resource: https://pqina.nl/blog/canvas-area-exceeds-the-maximum-limit/
    title: 'PQINA: Canvas area exceeds the maximum limit (iOS Safari: 16,777,216 pixels)'
  - id: png
    resource: https://www.w3.org/TR/png-3/
    title: 'W3C: PNG, third edition (width and height up to 2^31 - 1)'
  - id: nwn-minimap
    resource: https://github.com/hendrikgit/nwn_minimap
    title: 'hendrikgit/nwn_minimap: an area''s minimap as one image'
  - id: nwntools-minimap
    resource: https://nwntools.sourceforge.net/minimap-export.html
    title: NWN Area Mini-map Export Utility 1.0.1
  - id: prototype
    resource: tools/module-map-proto/
    title: 'The prototype on the branch module-map: extract.mjs, build.mjs, viewer/, and `mgv area --map-scale`; run on the base game''s XP1-Chapter 1 and Chapter2 modules on 2026-12-10'
---

# Module map: a stitched sheet of exteriors and a web viewer of linked areas

The owner asked for this[^owner]:

> A way to stitch together renders and produce an assembled map viewable as
> the raw image or scrollable in a web viewer as in the style of Project
> Zomboid's web maps. Exteriors link to interiors and vice versa rather than
> being rendered directly on the same sheet. Helpful to visualize from a top
> level how areas link together since they are normally siloed off from each
> other in engine.

This document proposes a command, `mgv map`. It gives the research, the
design, a prototype that works, the phases, and the decisions that are the
owner's. The owner ruled on its decisions on 2026-12-10 (section 7). Nothing here is built into a release. The prototype is on the branch
`module-map`.

## Summary

- `mgv map MODULE -o DIR` reads every area of a module and the links between
  the areas. It renders each area one time. It puts the exteriors on one
  sheet. It writes one stitched PNG and a web bundle.
- The web bundle is static files: one page, one script of data, one picture
  set for each area. It needs no server. It opens from `file://` and from
  any static host.
- An interior is not on the sheet. An interior is a page of its own. A
  marker on a door or a transition goes to the other end, and a Back button
  returns.
- A graph view shows which areas link to which, with the number of links.
- The prototype does all of this on two modules of the base game. It makes
  the map of a 79-area module in 21 seconds.

## 1. Research: how areas link

### 1.1 Doors and triggers

A door or a trigger that is an area transition has two fields in the area's
GIT file: `LinkedTo` (a tag) and `LinkedToFlags`. Moonglow Toolset has the
rule in one function, `mg_edit::transition::leads_to`[^transition-rs]:

| `LinkedTo` | `LinkedToFlags` | Destination |
| --- | --- | --- |
| empty | any | None. The object is not a transition. |
| a tag | 1 | The door that has the tag. |
| a tag | any other value (Aurora writes 2) | The waypoint that has the tag. |

- A link to a trigger is a link to the trigger's waypoint, `WP_` + the
  trigger's tag. Aurora makes that waypoint.[^transition-rs]
- When several objects have the same tag, the game takes the object that it
  loaded last: the area that is later in `Mod_Area_list`, then the higher
  place in the GIT list. The toolset has this order as
  `game_order`.[^transition-rs] This proposal did not measure it again in
  the game.
- The toolset compares tags byte for byte. The prototype does the same.
- A transition's click runs a script. With no script set, the game runs its
  own `nw_g0_transition` (later `x3_g0_transition`), which goes to the
  linked object.[^wiki-transitions] A builder can set a different click
  script. Then the fields do not tell the whole truth. The prototype does
  not look at the click script of an object that has `LinkedTo`. The real
  command must mark such a link (phase M4).

The prototype read two modules of the base game[^prototype]:

| Module | Areas | Static links | Links with no destination | Tags with two possible destinations |
| --- | --- | --- | --- | --- |
| XP1-Chapter 1 | 39 | 79 | 0 | 0 |
| Chapter2 | 79 | 174 (160 doors, 14 triggers) | 3 | 0 |

A link can go to a place in the same area (a stream crossing, a trapdoor).
The map shows such a link as a jump inside the page.

### 1.2 Which areas are exteriors

An area's ARE file has `Flags`, a mask: 1 is interior, 2 is underground,
4 is natural.[^wiki-shader] The prototype puts an area on the sheet when
the interior bit is not set.

The flag is the builder's statement, and it can be wrong. Chapter2 has one
area with a crypt tileset and no interior bit. The layout file (section 3.3)
lets a builder move an area to or from the sheet.

Areas are 2 by 2 to 32 by 32 tiles.[^wiki-area] A tile is 10 m (the
toolset's `mg_area::TILE_SIZE`).

### 1.3 Scripted jumps

A script can move a player with `ActionJumpToObject`, `JumpToObject`,
`ActionJumpToLocation`, `JumpToLocation`, or to a different module with
`StartNewModule`. No field of the module records the destination. A static
scan can read the script's text, and that is all.

The prototype scans the scripts on doors (`OnClick`, `OnOpen`,
`OnFailToOpen`), triggers (`OnClick`, `ScriptOnEnter`), and placeables
(`OnUsed`). When a script calls a jump function, the prototype looks at the
strings in its text. Each link gets a grade:

| Grade | Meaning | Marker |
| --- | --- | --- |
| static | `LinkedTo` leads to an object. | Full color. |
| dangling | `LinkedTo` names a tag that no door or waypoint has. | Red. |
| guessed | The script jumps, and its strings name objects in exactly one other area. | Hatched. |
| unknown | The script jumps, and its text does not give one area. | Red, with the script's name. |

Results[^prototype]: XP1-Chapter 1 has 23 guesses and 1 unknown. Chapter2
has 4 guesses and 2 unknown, one of which is a `StartNewModule` call (it
leaves the module). Most guesses are jumps inside one area (traps), which
the map leaves out.

What the scan cannot do, stated plainly:

- A tag that the script builds at run time (`"WP_" + GetTag(OBJECT_SELF)`).
- A jump in an include file, a conversation, or a script that a different
  script starts. The prototype does not follow these. The real command
  must follow includes and conversations (`ActionTaken` scripts), which the
  toolset can already read.
- A script that names two tags and uses one of them by a condition.
- A guess can be wrong: the string can be in the script for a different
  reason. That is why the map marks every guess as a guess.

A builder can add the links that the scan cannot find to the layout file.

### 1.4 Other tools in the NWN community

A search found no tool that stitches a module into one map or that draws
the graph of its transitions. `nwn_minimap`[^nwn-minimap] and the NWN Area
Mini-map Export Utility[^nwntools-minimap] each write one minimap for each
area. Neither shows links.

## 2. Research: Project Zomboid's web maps

- `map.projectzomboid.com` and `b42map.com` now redirect to `pzmap.org`.
  That site refused automated reads, so this proposal did not confirm what
  the live site runs.
- The open generator `pzmap2dzi`[^pzmap2dzi] writes Deep Zoom (DZI)
  pyramids with tiles of 1024 pixels, in WebP or JPEG, and a viewer page
  that uses OpenSeadragon with its canvas drawer.
- Its layers are separate pyramids or JSON marks: floors, rooms, zombie
  heat, foraging, a grid. The isometric view and the top view are two
  pyramids with a switch.
- Its viewer does not open from a disk: the page loads the `.dzi`
  descriptor over the network, and the browser refuses that from
  `file://`. The manual tells the user to start a local server.
- Its size shows why it needs a pyramid: the isometric base map is 404 GB
  and takes more than 12 hours. The top view is 67 MB and takes 53 minutes.

What this proposal takes from it: OpenSeadragon, pictures in levels, and
marks drawn over the pictures. What it does differently: no descriptor
files and no network reads, so that the page opens from `file://`. A
module is also much smaller than Knox Country: the largest area is 32 by 32
tiles, which is one picture of 2048 pixels at 64 pixels a tile.

OpenSeadragon 6.1.1 (BSD 3-Clause, 353 kB minified)[^osd] gives what the
map needs:

- Tile sources given as objects in the page, with no descriptor request.
- Many pictures in one world, each at its own place and size.
- HTML elements pinned to a point of the world, at a fixed size (markers,
  labels) or scaled with the picture (lines).

Leaflet with `CRS.Simple` can do the same work. It was not chosen because
its model is one map with tiles, and a module map is many pictures of
different sizes that move when the layout changes.

Browser limits: iOS Safari refuses a canvas of more than 16,777,216
pixels (4096 by 4096).[^canvas-ios] The PNG format allows 2^31 - 1 pixels
each way[^png], so the limit on a raw PNG is the program that opens it.
The web bundle does not draw one large picture: it draws each area's
picture at the level that the zoom needs.

## 3. Design

### 3.1 The command

```
mgv map MODULE -o DIR [--scale PIXELS] [--layout FILE] [--write-layout]
        [--no-objects] [--night] [--png-only | --graph-only] [--json]
```

- `MODULE` is what `mgv area` takes: a `.mod` or `.nwm` file, a module
  folder, or a nasher project. The haks come from `Mod_HakList`, from the
  user folder (`--user-dir`, `--hak`, `--folder` as on every command).
- `-o DIR` receives the bundle (section 3.5).
- `--graph-only` writes `graph.json` and stops. It needs no graphics card.
- `--json` prints what was written and the counts (areas, links by grade,
  areas with no links, transitions that do not fit the layout).
- The same input gives the same bytes, as the repository's rules demand.

The command lives in the viewer because the viewer owns headless pictures
and galleries, and `mgv area` is the start of it. The data side reuses the
toolset's crates: `mg-module` and `mg-gff` (IFO, ARE, GIT), `mg-area` and
`mg-render` (the pictures), `mg-tlk` (names), and `mg-edit`'s `transition`
module (the rule of section 1.1). `mg-edit` is a new dependency of the
viewer. The toolset's NWScript reader finds the jump calls (the prototype
uses regular expressions).

### 3.2 The pictures

`mgv area` fits a perspective camera to what the tiles show, so each
picture has its own scale. A map needs a known scale. The prototype adds
`mgv area --map-scale PIXELS` (hidden): the picture is exactly the area's
grid, `Width` by `Height` tiles, straight down, north up, at that many
pixels a tile. A point of the area is then a known pixel. The marker on a
door in the prototype is on the door.

The toolset's renderer has no orthographic camera. The prototype looks
from very far away through a narrow lens (0.004 radians): a wall 10 m high
at the edge of a 32-tile area leans by less than 0.05 m. An orthographic
camera in `mg-render` is the correct tool, and it is a request to the
toolset (MM-10).

The prototype draws exteriors with their roofs (`--no-fade`), so that a
village reads as a village. It draws interiors with the faded parts left
out and 1.5 stops brighter. Placed objects are drawn.

Each picture is saved at full size and at one half and one quarter, as
WebP. An area larger than 4096 pixels on a side (only at more than 128
pixels a tile) is cut into tiles of 512 pixels.

### 3.3 The layout of the sheet

Exteriors have no coordinates in the game. The transitions give hints.

1. **Edge transitions.** A transition less than 1.5 tiles from an edge of
   its area says that the destination is the neighbor on that side. The
   destination area goes beside that edge. It is moved along the edge
   until the transition and its arrival point are level with each other,
   so a road goes straight across the gap.
2. **Order.** The work starts at the module's entry area when it is an
   exterior, else at the largest exterior, and goes from area to area. Edge transitions are used before others.
3. **Overlaps.** An area that would lie on a placed area moves farther out
   in the same direction until it is clear.
4. **Other transitions between exteriors** (a door in the middle of the
   map) place the destination on the nearest side.
5. **Groups with no link between them** go side by side, the largest
   first.
6. **Areas with no links** are not on the sheet. The bundle lists them.

The hints contradict each other in real modules. In XP1-Chapter 1, the
south edge of Hilltop East leads to the west edge of the Foothills. The
layout cannot satisfy both ends. The map draws every transition between
two exteriors as a line: a full line where the two areas lie as the
transition says, a dashed line where they do not. In the prototype, 4 of
10 such lines are full in XP1-Chapter 1 and 16 of 27 in Chapter2. No
areas overlap in the two modules.

A builder knows the true geography. The **layout file** (`map.toml`
beside the module, or `--layout FILE`) overrides the automatic result.
`--write-layout` writes the automatic layout as a file to edit.

```toml
scale = 64                      # pixels a tile

[areas.q1rural]
at = [44, 12]                   # the west and north edges, in tiles
[areas.map_m2q3ka]
sheet = false                   # an exterior by its flag, drawn as a page
[areas.z_dm_lounge]
skip = true                     # not in the map

[[links]]                       # a link that the scan cannot find
from = "q1krumgut:GenericTrigger"
to = "q1footfarm:WP_REBECCA"
```

Because each area is its own picture, a change of the layout does not
render anything again. Only `graph.js` and the stitched PNG change.

### 3.4 Interiors as linked pages

- Each interior is a page: its picture, its markers, and a list of its
  links with the number of ways out and back.
- A marker on the sheet goes to the interior's page. The arrival point
  flashes, and a line of text says which area and which door the reader
  came from. Back returns.
- A marker to a different exterior moves the sheet to the arrival point.
- A later phase can group the interiors of one building (ground floor,
  upper floor, cellar) on one page, side by side. The builder groups them
  in the layout file, or the command groups interiors that link only to
  each other (MM-4).

### 3.5 The outputs

```
DIR/
  index.html              the page
  viewer.js, viewer.css   the viewer (the same files for every module)
  openseadragon.min.js    OpenSeadragon, with its license
  graph.js                the areas, the links, the layout (window.MODULE_MAP)
  graph.json              the same data for other tools
  sheet.png               the stitched sheet of exteriors
  a/RESREF.webp           an area's picture; RESREF.2.webp and RESREF.4.webp are smaller levels
```

**The stitched PNG** in the prototype is the pictures alone: no names, no
lines, no markers. Such a picture does not show how the areas link, which
is the purpose of the map. MM-13 asks what the command draws on it.

It is the sheet at 32 pixels a tile by default (half of
the area pictures' scale). XP1-Chapter 1 gives 1472 by 1472 pixels (1.5
MB). Chapter2 gives 4064 by 2400 (the sheet is 127 by 75 tiles). When a
side would be longer than 16,384 pixels, the command lowers the scale and
says so (MM-8).

**The web bundle** must open from `file://`. That gives these rules, and
the prototype obeys them:

- The data is a script (`graph.js`), not a file that the page fetches.
- No ES modules, no network reads, no CDN.
- OpenSeadragon draws with its canvas drawer, as pzmap2dzi's page does.
  The prototype did not try the WebGL drawer from `file://`.
- The view is in the address (`#a=RESREF`, `#graph`), so a link to one
  area can be sent, and the browser's Back and Forward move between the
  views.

What the page does:

| Feature | In the prototype |
| --- | --- |
| Pan and zoom, mouse and touch | Yes |
| The sheet of exteriors, each area with its name | Yes |
| Markers on transitions, by grade and by kind of destination | Yes. XP1-Chapter 1 has no guessed link between two areas, so its map shows no hatched marker. |
| A click on a marker goes to the other end, and the page's Back button returns | Yes |
| A link to one area by its address | Yes (a change of the address changes the view; the browser's Back button was not tested) |
| Lines between exteriors, dashed where the layout does not fit | Yes |
| A graph of all areas with the number of links on each line | Yes (labels overlap in dense parts) |
| Search by name, tag, or resource name | Yes |
| A list of each area's links (out and back) | Yes |
| Layers (objects on or off, day or night, map notes, walkmesh) | No. A later phase: each layer is a second picture set. |

### 3.6 Cost

Measured with the prototype on this machine (one graphics device, areas
drawn one after the other, base game only)[^prototype]:

| Module | Areas drawn | Time, all steps | Bundle | Area pictures (PNG, before WebP) |
| --- | --- | --- | --- | --- |
| XP1-Chapter 1 | 38 | 12 s | 4.1 MB | - |
| Chapter2 | 77 | 21 s | 8.8 MB | 43 MB |

One area takes less than 1 second. From these numbers, a module of 600
areas takes about 3 minutes and about 70 MB at 64 pixels a tile. That is
an estimate. A module with many haks loads slower, and this proposal
measured none.

The real command keeps each area's picture by a key (the area's files,
its tiles and textures, the options), as `mgv gallery` does, so a second
run draws only what changed.

## 4. The prototype

On the branch `module-map`:

- `mgv area --map-scale PIXELS` (hidden) and its camera, with a unit test
  (`crates/mgv-stage/src/area.rs`).
- `tools/module-map-proto/extract.mjs`: the graph of a module, through
  `mg gff` and `mg tlk`.
- `tools/module-map-proto/build.mjs`: the pictures, the layout, the
  stitched PNG, and the bundle.
- `tools/module-map-proto/viewer/`: the page.

To run it on a module of the base game:

```sh
mg unpack "$NWN_ROOT/data/nwm/XP1-Chapter 1.nwm" target/mm/unpack
node tools/module-map-proto/extract.mjs target/mm/unpack target/mm/graph.json
# OpenSeadragon's openseadragon.min.js goes in target/mm/xp1/
node tools/module-map-proto/build.mjs target/mm/graph.json \
  "$NWN_ROOT/data/nwm/XP1-Chapter 1.nwm" target/mm/xp1/map --mgv target/release/mgv
```

The prototype's scripts are not the product. They are JavaScript, they
call `mg` and ImageMagick, and they have no tests. The product is Rust in
the viewer's crates. No picture of game content is in the repository: the
prototype's output is in `target/`, and the owner's review page shows it.

## 5. Phases

| Phase | Work | Done when |
| --- | --- | --- |
| M1 | The graph: a crate `mgv-map` reads areas and links with `mg-edit`'s rule, grades them, and writes `graph.json` (`mgv map --graph-only`). | Unit tests on a module that the tests author. A corpus test reads the base game's modules and holds the counts of section 1.1. |
| M2 | The map camera in `mgv area` (public `--map-scale`), the layout, the layout file, and the stitched PNG. | Unit tests of the layout (edge placement, overlaps, groups, the file's overrides). An image test: a marker's pixel is the door's place. |
| M3 | The web bundle: the viewer, OpenSeadragon, search, the graph view, links by address. | A test opens the bundle's data and checks every link's two ends. The owner opens it on a phone. A manual chapter. |
| M4 | Scripted links with includes and conversations, grouped interiors, the picture cache, layers. | Each with its tests. Each is a decision when M3 is in use. |
| M5 | A Module Map window in the viewer, or a view in the toolset. | A decision of its own (MM-11). |

M1 to M3 are one release of the viewer. Requests to the toolset (section
6) do not block them.

## 6. Requests to Moonglow Toolset

These go to `PLAN.md` section 10 when the work starts. The viewer has a
way to work without each.

- **An orthographic camera in `mg-render`.** Until then: the far camera
  with a narrow lens (section 3.2).
- **`mg_edit::transition` in a crate below `mg-edit`**, or the viewer
  takes `mg-edit` as a dependency. Until then: the dependency.
- **A function that lists a script's jump calls and their string
  arguments**, from the toolset's NWScript parser. Until then: a text
  scan, as in the prototype.

## 7. Decisions for the owner

**Ruled on 2026-12-10.** The owner answered with the line below: option A
for each of MM-1 to MM-13. Column A of the table is the design to build.
The work starts at phase M1.

**MM-12 amended on 2026-12-12.** The viewer's pure-Rust WebP encoder
writes only lossless WebP, 8 to 13 times the size of lossy. The owner
answered "Map pictures: A" to the new choice: JPEG at quality 85 for the
area pictures (they are opaque), the stitched sheet in PNG. The table's
MM-12 row below is the question as first asked.

Each decision has a recommendation. One line answers all of them:

```
MM-1: A, MM-2: A, MM-3: A, MM-4: A, MM-5: A, MM-6: A, MM-7: A, MM-8: A, MM-9: A, MM-10: A, MM-11: A, MM-12: A, MM-13: A
```

| ID | Question | A (recommended) | B | C |
| --- | --- | --- | --- | --- |
| MM-1 | Where does the command live? | `mgv map` in the viewer, on the toolset's crates. | `mg map` in the toolset. | Both, on one shared crate in the toolset. |
| MM-2 | Which areas are on the sheet? | The areas without the interior flag. The layout file can move an area. | The flag and the tileset's kind together. | All areas above ground, interiors too, as insets. |
| MM-3 | How are exteriors placed? | Automatic from the transitions, and a layout file overrides it. | Automatic only. | The builder's layout file only. |
| MM-4 | How is an interior shown? | One page for each interior. Grouped pages for a building come in M4. | Grouped pages from the start. | Insets on the sheet beside their doors. |
| MM-5 | Which viewer library? | OpenSeadragon 6, shipped in the bundle (353 kB, BSD). | Leaflet with `CRS.Simple`. | Moonglow's own pan and zoom code, no library. |
| MM-6 | The default scale? | 64 pixels a tile for exteriors, up to 96 for interiors, `--scale` changes it. | 32 pixels a tile (bundles a quarter of the size). | 128 pixels a tile (bundles four times the size). |
| MM-7 | Scripted jumps? | Shown, marked as guesses, in three grades. The layout file adds links by hand. | Static links only. | Links from the layout file only, no scan of scripts. |
| MM-8 | The stitched PNG of a very large sheet? | One PNG. Above 16,384 pixels a side the scale goes down, with a message. | Several PNGs, one for each group of linked exteriors. | One PNG at any size. |
| MM-9 | The look of the pictures? | Exteriors with roofs, interiors opened and 1.5 stops brighter, objects drawn, by day. | True to the game everywhere (interiors are dark). | The even working light everywhere. |
| MM-10 | The projection? | Ask the toolset for an orthographic camera. Use the far camera until it comes. | Keep the far camera. | Use the game's minimap tiles, not renders. |
| MM-11 | A window for the map? | The command first. A window is a later decision, after the bundle is in use. | A Module Map window in the viewer in the same release. | The toolset shows the map (Module menu). |
| MM-12 | Picture format in the bundle? | WebP. | PNG (several times the size). | JPEG (no transparency, older browsers). |
| MM-13 | What is drawn on the stitched PNG? | The areas' names and the lines between exteriors. `--plain` leaves them out. | The pictures alone, as in the prototype. | Names, lines, and a number at each door, with a legend file that lists where each number leads. |

## 8. What this proposal did not check

- A real phone. The page was checked in Firefox, headless, at a phone's
  width, from `file://`: the sheet, an interior, the graph, and a click
  through a marker (a scripted click, not a touch). Touch gestures and
  iOS Safari were not checked. Chromium was not checked. The browser's
  Back button and OpenSeadragon's WebGL drawer were not checked.
- Leaflet. Its `CRS.Simple` documentation could not be read during this
  work, so what section 2 and MM-5 say about Leaflet is from memory.
- A module with haks, and a module of more than 79 areas.
- The game's pick among objects of one tag, and whether the game compares
  tags with or without case. Both come from the toolset's code.
- What `pzmap.org` runs today.
- Scripted jumps in conversations and include files.

[^owner]: The owner's request for an assembled module map (2026-12-10)
[^transition-rs]: Moonglow Toolset 5.21.1: mg_edit::transition
[^wiki-shader]: nwn.wiki: Shader Engine Support
[^wiki-transitions]: nwn.wiki: Area Transitions
[^wiki-area]: nwn.wiki: Area
[^pzmap2dzi]: pzmap2dzi: README and docs
[^osd]: OpenSeadragon 6.1.1: examples
[^canvas-ios]: PQINA: Canvas area exceeds the maximum limit
[^png]: W3C: PNG, third edition
[^nwn-minimap]: hendrikgit/nwn_minimap
[^nwntools-minimap]: NWN Area Mini-map Export Utility 1.0.1
[^prototype]: The prototype on the branch module-map
