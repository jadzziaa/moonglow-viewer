#!/usr/bin/env node
// Prototype for docs/module-map-proposal.md: reads an unpacked module's
// IFO, ARE, GIT and script sources (through `mg gff`) and writes the area
// graph as JSON. Usage: extract.mjs UNPACKED_DIR OUT.json
//
// A link has a grade:
//   static   a door's or trigger's LinkedTo, resolved to its destination
//   dangling a LinkedTo whose tag no door or waypoint of the module has
//   guessed  a script of the object calls a jump function and names, as a
//            string, the tag of exactly one object in another area
//   unknown  a script of the object calls a jump function and the target
//            cannot be read from its text
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [dir, out] = process.argv.slice(2);
const mg = (...args) =>
  execFileSync("mg", args, { maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] }).toString();
const gff = (f) => JSON.parse(mg("gff", join(dir, f)));
const v = (s, k, d) => (s[k] ? s[k].value : d);

const ifo = gff("module.ifo");
const order = v(ifo, "Mod_Area_list", []).map((a) => v(a, "Area_Name", "").toLowerCase());
const files = readdirSync(dir).filter((f) => f.endsWith(".are")).map((f) => f.slice(0, -4));
// (An area the list leaves out is never the game's pick: it sorts first.)
files.sort((a, b) => order.indexOf(a) - order.indexOf(b) || a.localeCompare(b));

const areas = {};
const strrefs = new Set();
const placed = []; // every door, waypoint, trigger and placeable, in load order
const name = (s) => {
  const l = (s.Name || {}).value || {};
  const texts = Object.entries(l).filter(([k]) => k !== "id").map(([, t]) => String(t));
  if (texts.length) return texts[0];
  if (l.id !== undefined && l.id !== 4294967295) {
    strrefs.add(l.id);
    return { strref: l.id };
  }
  return "";
};

for (const resref of files) {
  const are = gff(resref + ".are");
  const git = gff(resref + ".git");
  const flags = v(are, "Flags", 0);
  const a = (areas[resref] = {
    resref,
    name: name(are),
    tag: v(are, "Tag", ""),
    tileset: v(are, "Tileset", ""),
    w: v(are, "Width", 0),
    h: v(are, "Height", 0),
    interior: !!(flags & 1),
    underground: !!(flags & 2),
    natural: !!(flags & 4),
    links: [],
  });
  const put = (kind, s, x, y, scripts) => {
    const o = { area: resref, kind, x, y, tag: v(s, "Tag", ""), scripts: scripts.map((k) => v(s, k, "")).filter(Boolean) };
    const to = v(s, "LinkedTo", "");
    if (kind !== "waypoint" && to && v(s, "LinkedToFlags", 0)) Object.assign(o, { to, flags: v(s, "LinkedToFlags", 0) });
    placed.push(o);
  };
  for (const d of v(git, "Door List", []))
    put("door", d, v(d, "X", 0), v(d, "Y", 0), ["OnClick", "OnOpen", "OnFailToOpen", "OnUsed"]);
  for (const t of v(git, "TriggerList", [])) {
    const pts = v(t, "Geometry", []).map((p) => [v(p, "PointX", 0), v(p, "PointY", 0)]);
    const mid = (i) => (Math.min(...pts.map((p) => p[i])) + Math.max(...pts.map((p) => p[i]))) / 2 || 0;
    put("trigger", t, v(t, "XPosition", 0) + mid(0), v(t, "YPosition", 0) + mid(1), ["OnClick", "ScriptOnEnter"]);
  }
  for (const p of v(git, "Placeable List", [])) put("placeable", p, v(p, "X", 0), v(p, "Y", 0), ["OnUsed"]);
  for (const w of v(git, "WaypointList", [])) put("waypoint", w, v(w, "XPosition", 0), v(w, "YPosition", 0), []);
}

// The game's pick among objects of one tag, as Moonglow Toolset's
// mg_edit::transition::game_order has it: the object loaded last (the
// later area of Mod_Area_list, then the higher place in its GIT list),
// never the linking object itself. LinkedToFlags 1: a door; else a waypoint.
const byTag = (kind, tag, except) => placed.filter((o) => o.kind === kind && o.tag === tag && o !== except);
const stats = { static: 0, dangling: 0, guessed: 0, unknown: 0, duplicateTags: 0 };
for (const o of placed) {
  if (!o.to) continue;
  const hits = byTag(o.flags === 1 ? "door" : "waypoint", o.to, o);
  const hit = hits[hits.length - 1];
  const l = { kind: o.kind, x: o.x, y: o.y, tag: o.tag, to: o.to, grade: hit ? "static" : "dangling" };
  if (hit) Object.assign(l, { toArea: hit.area, tx: hit.x, ty: hit.y });
  if (new Set(hits.map((h) => h.area)).size > 1) {
    l.candidates = [...new Set(hits.map((h) => h.area))];
    stats.duplicateTags++;
  }
  stats[l.grade]++;
  areas[o.area].links.push(l);
}

// Scripted jumps: the text of the object's scripts, comments taken out.
const JUMP = /\b(ActionJumpToObject|ActionJumpToLocation|JumpToObject|JumpToLocation|StartNewModule)\b/;
const source = {};
const scriptText = (s) => {
  const f = join(dir, s.toLowerCase() + ".nss");
  return (source[s] ??= existsSync(f)
    ? readFileSync(f, "latin1").replace(/\/\/.*$/gm, "").replace(/\/\*[\s\S]*?\*\//g, "")
    : "");
};
for (const o of placed) {
  if (o.to) continue;
  for (const s of o.scripts) {
    const text = scriptText(s);
    if (!JUMP.test(text)) continue;
    const l = { kind: o.kind, x: o.x, y: o.y, tag: o.tag, script: s, grade: "unknown" };
    if (/\bStartNewModule\b/.test(text)) l.leavesModule = (text.match(/StartNewModule\s*\(\s*"([^"]*)"/) || [])[1] || true;
    const tags = [...text.matchAll(/"([^"\n]{1,32})"/g)].map((m) => m[1]);
    const hits = [...new Set(tags)].flatMap((t) => placed.filter((p) => p.tag === t && p !== o));
    const far = hits.filter((h) => h.area !== o.area);
    const pick = far.length ? far : hits;
    if (pick.length && new Set(pick.map((h) => h.area)).size === 1) {
      const hit = pick[pick.length - 1];
      Object.assign(l, { grade: "guessed", to: hit.tag, toArea: hit.area, tx: hit.x, ty: hit.y });
    } else if (pick.length) l.candidates = [...new Set(pick.map((h) => h.area))];
    stats[l.grade]++;
    areas[o.area].links.push(l);
    break;
  }
}

if (strrefs.size) {
  const names = Object.fromEntries(
    mg("tlk", ...[...strrefs].map(String)).split("\n").filter(Boolean).map((l) => l.split("\t")),
  );
  for (const a of Object.values(areas)) if (a.name.strref !== undefined) a.name = names[a.name.strref] || `(${a.name.strref})`;
}
writeFileSync(out, JSON.stringify({ module: v(ifo, "Mod_Tag", ""), entry: v(ifo, "Mod_Entry_Area", ""), order: files, areas, stats }, null, 1));
console.log(`${files.length} areas`, JSON.stringify(stats));
