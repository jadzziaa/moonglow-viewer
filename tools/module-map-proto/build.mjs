#!/usr/bin/env node
// Prototype for docs/module-map-proposal.md: from extract.mjs's graph and
// a module, renders every area with `mgv area --map-scale`, lays the
// exteriors out on one sheet, and writes the web bundle and the stitched
// PNG. Usage: build.mjs GRAPH.json MODULE OUT_DIR [--mgv PATH] [--no-render]
//
// Needs ImageMagick (`magick`) for the picture levels and the stitched
// sheet. The real command does this in process (the `image` crate).
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const opt = (name) => (args.includes(name) ? args.splice(args.indexOf(name), 2)[1] : undefined);
const flag = (name) => args.includes(name) && !!args.splice(args.indexOf(name), 1);
const mgv = opt("--mgv") || "mgv";
const noRender = flag("--no-render");
const [graphFile, module, out] = args;
const here = dirname(fileURLToPath(import.meta.url));
const g = JSON.parse(readFileSync(graphFile, "utf8"));
const areas = g.order.map((r) => g.areas[r]);
const run = (cmd, a) => execFileSync(cmd, a, { stdio: ["ignore", "pipe", "ignore"] });

// --- Which areas are on the sheet -----------------------------------------
// (The proposal's MM-2: the Interior flag decides.) Guessed jumps inside one
// area are a script's own business (traps, cutscenes), not links of the map.
for (const a of areas) {
  a.links = a.links.filter((l) => !(l.grade === "guessed" && l.toArea === a.resref));
  a.sheet = !a.interior;
}
const linked = new Set();
for (const a of areas)
  for (const l of a.links)
    if (l.toArea && l.toArea !== a.resref) linked.add(a.resref).add(l.toArea);
    else if (l.grade !== "static") linked.add(a.resref);
for (const a of areas) a.unlinked = !linked.has(a.resref);

// --- Layout of the sheet, in tiles, y up (north) ---------------------------
const T = 10; // meters a tile
const NEAR = 1.5; // tiles from an edge that make a transition an edge transition
const GAP = 1; // tiles between neighbors
const side = (a, x, y) => {
  const d = { W: x / T, E: a.w - x / T, S: y / T, N: a.h - y / T };
  const [s, near] = Object.entries(d).sort((p, q) => p[1] - q[1])[0];
  return { s, edge: near <= NEAR };
};
const sheet = areas.filter((a) => a.sheet && !a.unlinked);
const edges = [];
for (const a of sheet)
  for (const l of a.links)
    if (l.grade === "static" && l.toArea !== a.resref && g.areas[l.toArea].sheet)
      edges.push({ a, b: g.areas[l.toArea], l, ...side(a, l.x, l.y) });
const overlaps = (p, q) =>
  p.x < q.x + q.w + GAP && q.x < p.x + p.w + GAP && p.y < q.y + q.h + GAP && q.y < p.y + p.h + GAP;
const STEP = { E: [1, 0], W: [-1, 0], N: [0, 1], S: [0, -1] };
const OPPOSITE = { E: "W", W: "E", N: "S", S: "N" };
// `b` beside `a` on its side `s`, the two ends of the transition level
// with each other along the edge; pushed farther out while it overlaps.
const beside = (a, b, s, ax, ay, bx, by, placed) => {
  const p = { x: Math.round(a.x + (ax - bx) / T), y: Math.round(a.y + (ay - by) / T), w: b.w, h: b.h };
  if (s === "E") p.x = a.x + a.w + GAP;
  if (s === "W") p.x = a.x - b.w - GAP;
  if (s === "N") p.y = a.y + a.h + GAP;
  if (s === "S") p.y = a.y - b.h - GAP;
  let pushed = 0;
  while (placed.some((q) => overlaps(p, q))) {
    p.x += STEP[s][0];
    p.y += STEP[s][1];
    pushed++;
  }
  Object.assign(b, { x: p.x, y: p.y, pushed });
};
const components = [];
const todo = new Set(sheet);
const first = (set) => [...set].sort((p, q) => (q.resref === g.entry) - (p.resref === g.entry) || q.w * q.h - p.w * p.h)[0];
while (todo.size) {
  const root = first(todo);
  Object.assign(root, { x: 0, y: 0 });
  todo.delete(root);
  const placed = [root];
  for (let i = 0; i < placed.length; i++) {
    const a = placed[i];
    // Edge transitions first: they say most about where a neighbor lies.
    const out = edges.filter((e) => e.a === a && todo.has(e.b)).sort((p, q) => q.edge - p.edge);
    for (const e of out)
      if (todo.has(e.b)) {
        beside(a, e.b, e.s, e.l.x, e.l.y, e.l.tx, e.l.ty, placed);
        todo.delete(e.b);
        placed.push(e.b);
      }
    for (const e of edges.filter((e) => e.b === a && todo.has(e.a)))
      if (todo.has(e.a)) {
        beside(a, e.a, OPPOSITE[e.s], e.l.tx, e.l.ty, e.l.x, e.l.y, placed);
        todo.delete(e.a);
        placed.push(e.a);
      }
  }
  components.push(placed);
}
// Components side by side, the largest first; then y turned down (pictures).
components.sort((p, q) => q.length - p.length);
let left = 0;
let top = -Infinity;
for (const c of components) top = Math.max(top, ...c.map((a) => a.y + a.h - Math.min(...c.map((b) => b.y))));
for (const c of components) {
  const x0 = Math.min(...c.map((a) => a.x));
  const y0 = Math.min(...c.map((a) => a.y));
  for (const a of c) Object.assign(a, { x: a.x - x0 + left, y: top - (a.y - y0) - a.h });
  left = Math.max(...c.map((a) => a.x + a.w)) + 3;
}
const sheetW = left - 3;
const sheetH = Math.max(...sheet.map((a) => a.y + a.h));
// A transition "fits" where its destination really is the neighbor on that side.
let fits = 0;
for (const e of edges) {
  const [dx, dy] = STEP[e.s];
  const want = { x: e.a.x + dx * (dx > 0 ? e.a.w + GAP : e.b.w + GAP), y: e.a.y - dy * (dy > 0 ? e.b.h + GAP : e.a.h + GAP) };
  // ...and the way arrives at the edge that faces the one it left by.
  const arrives = side(e.b, e.l.tx, e.l.ty);
  e.l.fits = e.edge && arrives.edge && arrives.s === OPPOSITE[e.s] && (dx ? e.b.x === want.x : e.b.y === want.y);
  fits += e.l.fits;
}

// --- Pictures ---------------------------------------------------------------
const PX = { sheet: 64, page: 96 };
mkdirSync(join(out, "a"), { recursive: true });
const raw = join(out, "..", "raw");
mkdirSync(raw, { recursive: true });
for (const a of areas) {
  if (a.unlinked) continue;
  a.px = a.sheet ? PX.sheet : Math.min(PX.page, Math.floor(2048 / Math.max(a.w, a.h) / 4) * 4);
  const png = join(raw, a.resref + ".png");
  if (!noRender && !existsSync(png)) {
    // One at a time: one GPU device.
    const look = a.sheet ? ["--no-fade"] : ["--exposure", "1.5"];
    run(mgv, ["area", module, a.resref, "--map-scale", String(a.px), "--objects", "--no-user-dir", ...look, "-o", png]);
  }
  a.levels = [];
  for (let d = 1, i = 0; i < 3 && (d === 1 || (a.w * a.px) / d >= 192); d *= 2, i++) {
    const f = `a/${a.resref}${d > 1 ? "." + d : ""}.webp`;
    if (!existsSync(join(out, f)))
      run("magick", [png, "-background", "black", "-alpha", "remove", "-resize", `${100 / d}%`, "-quality", "82", join(out, f)]);
    a.levels.unshift({ url: f, width: Math.round((a.w * a.px) / d), height: Math.round((a.h * a.px) / d) });
  }
}
// The stitched sheet, 32 pixels a tile.
const S = 32;
const comp = ["-size", `${sheetW * S}x${sheetH * S}`, "xc:#14161a"];
for (const a of sheet) comp.push("(", join(raw, a.resref + ".png"), "-resize", `${a.w * S}x${a.h * S}!`, ")", "-geometry", `+${a.x * S}+${a.y * S}`, "-composite");
run("magick", [...comp, "-depth", "8", join(out, "sheet.png")]);

// --- The graph view's layout: sheet areas where they lie, the rest relaxed --
const nodes = areas.filter((a) => !a.unlinked);
const pair = {};
for (const a of nodes)
  for (const l of a.links)
    if (l.toArea && l.toArea !== a.resref) {
      const k = [a.resref, l.toArea].sort().join("|");
      (pair[k] ||= { a: k.split("|")[0], b: k.split("|")[1], n: 0, guessed: true }).n++;
      if (l.grade === "static") pair[k].guessed = false;
    }
const pairs = Object.values(pair);
const pos = {};
for (const a of sheet) pos[a.resref] = { x: a.x + a.w / 2, y: a.y + a.h / 2, pin: true };
let grew = true;
for (let ring = 0; grew; ring++) {
  grew = false;
  for (const a of nodes) {
    if (pos[a.resref]) continue;
    const p = pairs.find((p) => (p.a === a.resref && pos[p.b]) || (p.b === a.resref && pos[p.a]));
    if (!p && nodes.some((n) => pos[n.resref])) continue;
    const from = p ? pos[p.a === a.resref ? p.b : p.a] : { x: sheetW / 2, y: sheetH + 6 };
    const turn = (Object.keys(pos).length * 2.399963) % (2 * Math.PI); // the golden angle: spread, the same each run
    pos[a.resref] = { x: from.x + 5 * Math.cos(turn), y: from.y + 5 * Math.sin(turn) };
    grew = true;
  }
}
for (const a of nodes) pos[a.resref] ||= { x: sheetW / 2, y: sheetH + 8 };
for (let it = 0; it < 400; it++) {
  const f = Object.fromEntries(nodes.map((a) => [a.resref, [0, 0]]));
  for (const a of nodes)
    for (const b of nodes) {
      if (a === b) continue;
      const [dx, dy] = [pos[a.resref].x - pos[b.resref].x, pos[a.resref].y - pos[b.resref].y];
      const d2 = Math.max(dx * dx + dy * dy, 0.25);
      const reach = pos[b.resref].pin ? Math.max(b.w, b.h) / 2 + 3 : 3;
      const k = (reach * reach) / d2;
      f[a.resref][0] += (dx / Math.sqrt(d2)) * k;
      f[a.resref][1] += (dy / Math.sqrt(d2)) * k;
    }
  for (const p of pairs) {
    const [dx, dy] = [pos[p.b].x - pos[p.a].x, pos[p.b].y - pos[p.a].y];
    const d = Math.hypot(dx, dy) || 1;
    const rest = (pos[p.a].pin ? Math.max(g.areas[p.a].w, g.areas[p.a].h) / 2 : 0) + (pos[p.b].pin ? Math.max(g.areas[p.b].w, g.areas[p.b].h) / 2 : 0) + 4;
    const k = (d - rest) * 0.08;
    f[p.a][0] += (dx / d) * k;
    f[p.a][1] += (dy / d) * k;
    f[p.b][0] -= (dx / d) * k;
    f[p.b][1] -= (dy / d) * k;
  }
  for (const a of nodes) {
    if (pos[a.resref].pin) continue;
    const [fx, fy] = f[a.resref];
    const m = Math.min(1, 1.5 / (Math.hypot(fx, fy) || 1));
    pos[a.resref].x += fx * m;
    pos[a.resref].y += fy * m;
  }
}

// --- The bundle --------------------------------------------------------------
const r1 = (n) => Math.round(n * 10) / 10;
const data = {
  module: g.module,
  entry: g.entry,
  sheet: { w: sheetW, h: sheetH, png: "sheet.png" },
  stats: { ...g.stats, areas: areas.length, onSheet: sheet.length, sheetLinks: edges.length, sheetLinksThatFit: fits },
  unlinked: areas.filter((a) => a.unlinked).map((a) => ({ resref: a.resref, name: a.name })),
  pairs,
  areas: Object.fromEntries(
    nodes.map((a) => [
      a.resref,
      {
        name: a.name,
        tag: a.tag,
        w: a.w,
        h: a.h,
        kind: a.sheet ? "exterior" : a.underground ? "underground" : "interior",
        natural: a.natural,
        tileset: a.tileset,
        ...(a.sheet ? { x: a.x, y: a.y } : {}),
        gx: r1(pos[a.resref].x),
        gy: r1(pos[a.resref].y),
        levels: a.levels,
        // A link's place is in tiles from the picture's top left corner.
        links: a.links.map((l) => ({
          kind: l.kind,
          grade: l.grade,
          x: r1(l.x / T),
          y: r1(a.h - l.y / T),
          tag: l.tag,
          ...(l.toArea ? { to: l.toArea, tx: r1(l.tx / T), ty: r1(g.areas[l.toArea].h - l.ty / T) } : {}),
          ...(l.to ? { target: l.to } : {}),
          ...(l.script ? { script: l.script } : {}),
          ...(l.leavesModule ? { leaves: l.leavesModule } : {}),
          ...(l.candidates ? { candidates: l.candidates } : {}),
          ...(l.fits !== undefined ? { fits: l.fits } : {}),
        })),
      },
    ]),
  ),
};
writeFileSync(join(out, "graph.js"), "window.MODULE_MAP = " + JSON.stringify(data) + ";\n");
for (const f of ["index.html", "viewer.js", "viewer.css"]) copyFileSync(join(here, "viewer", f), join(out, f));
const osd = join(out, "..", "openseadragon.min.js");
if (existsSync(osd)) copyFileSync(osd, join(out, "openseadragon.min.js"));
else console.error("no openseadragon.min.js beside the bundle's folder: put OpenSeadragon's build there");
console.log(`${nodes.length} areas drawn, ${sheet.length} on a sheet ${sheetW}×${sheetH} tiles, ` +
  `${fits} of ${edges.length} sheet transitions fit their neighbor, ${data.unlinked.length} unlinked`);
