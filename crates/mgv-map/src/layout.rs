//! The layout of the sheet (docs/module-map-proposal.md §3.3): which areas
//! are drawn on one sheet and where, which are pages, which are left out,
//! and which transitions between exteriors the layout keeps true.
//!
//! Exteriors have no coordinates in the game. A door or trigger less than
//! 1.5 tiles from the edge of its area says that the area it leads to lies
//! on that side. The hints contradict each other in real modules, so the
//! layout draws what it can and says which lines do not fit ([`Line`]).
//! A builder's layout file ([`LayoutFile`], `map.toml`) overrides the
//! result. Nothing here needs a graphics card.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Grade, Graph, Link};

/// The default scale: pixels a tile for areas on the sheet (MM-6).
pub const DEFAULT_SCALE: u32 = 64;
/// The smallest and the largest scale (pixels a tile).
pub const SCALES: std::ops::RangeInclusive<u32> = 4..=512;
/// The longest side of the stitched PNG, pixels (MM-8).
pub const MAX_SHEET_SIDE: u32 = 16_384;
/// The longest side of a page's picture the scale aims for, pixels.
const PAGE_SIDE: u32 = 2048;
/// Meters a tile.
pub const TILE_METERS: f64 = 10.0;
const TILE: f64 = TILE_METERS;
/// A transition this near an edge (tiles) is an edge transition.
const NEAR: f64 = 1.5;
/// Tiles between neighbors, and between groups with no link.
const GAP: i64 = 1;
const BETWEEN: i64 = 3;

/// What an area is in the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Drawn on the sheet, at a place.
    Sheet,
    /// Drawn as a page of its own (an interior, by default).
    Page,
    /// Left out by the layout file.
    Skipped,
    /// No link leads from or to it: it has no picture.
    Unlinked,
}

/// The side of an area a transition leaves by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    West,
    East,
    South,
    North,
}

impl Side {
    /// In the order the prototype breaks ties.
    const ALL: [Side; 4] = [Side::West, Side::East, Side::South, Side::North];

    /// The step outward, north up.
    fn step(self) -> (i64, i64) {
        match self {
            Side::East => (1, 0),
            Side::West => (-1, 0),
            Side::North => (0, 1),
            Side::South => (0, -1),
        }
    }

    fn opposite(self) -> Side {
        match self {
            Side::East => Side::West,
            Side::West => Side::East,
            Side::North => Side::South,
            Side::South => Side::North,
        }
    }
}

/// An area's place in the map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub resref: String,
    pub role: Role,
    /// Pixels a tile of its picture (areas with a picture).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<u32>,
    /// On the sheet: the area's west and north edges, in tiles from the
    /// sheet's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[u32; 2]>,
}

/// A transition between two areas of the sheet, drawn as a line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    /// The link, by its place in the graph's list.
    pub link: usize,
    pub from: String,
    pub to: String,
    /// The side of `from` the transition is on (static links).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// The two areas lie as the transition says.
    pub fits: bool,
}

/// The layout of a module's map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Layout {
    /// Pixels a tile for areas on the sheet.
    pub scale: u32,
    /// Pixels a tile of the stitched PNG (half of `scale`, lowered where
    /// a side would pass [`MAX_SHEET_SIDE`]).
    pub sheet_scale: u32,
    pub sheet_lowered: bool,
    /// The sheet's size in tiles.
    pub width: u32,
    pub height: u32,
    /// Every area of the graph, in its order.
    pub areas: Vec<Place>,
    pub lines: Vec<Line>,
}

/// Why a layout file is no good.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError {
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(n) => write!(f, "line {n}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for LayoutError {}

/// What the layout file says of one area.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaRule {
    /// The area's west and north edges, in tiles from the sheet's.
    pub at: Option<[i64; 2]>,
    /// On the sheet (true) or a page (false), against its flag.
    pub sheet: Option<bool>,
    /// Not in the map.
    #[serde(default)]
    pub skip: bool,
}

/// A link the scan cannot find, as `AREA:TAG` at each end.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualLink {
    pub from: String,
    pub to: String,
}

/// The builder's layout file (§3.3): `map.toml` beside the module.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutFile {
    /// Pixels a tile (the command's `--scale` wins).
    pub scale: Option<u32>,
    #[serde(default)]
    pub areas: BTreeMap<String, AreaRule>,
    #[serde(default)]
    pub links: Vec<ManualLink>,
    #[serde(skip)]
    area_lines: BTreeMap<String, usize>,
    #[serde(skip)]
    link_lines: Vec<usize>,
}

fn line_at(text: &str, offset: usize) -> usize {
    let end = offset.min(text.len());
    text.as_bytes()[..end].iter().filter(|&&b| b == b'\n').count() + 1
}

fn split_end(s: &str) -> Option<(&str, &str)> {
    let (area, tag) = s.split_once(':')?;
    (!area.trim().is_empty() && !tag.trim().is_empty()).then_some((area.trim(), tag.trim()))
}

impl LayoutFile {
    /// Reads a layout file. A mistake is an error with its line.
    pub fn parse(text: &str) -> Result<LayoutFile, LayoutError> {
        let mut file: LayoutFile = toml::from_str(text).map_err(|e| LayoutError {
            line: e.span().map(|s| line_at(text, s.start)),
            message: e.message().trim().to_string(),
        })?;
        // The lines of the tables, for the errors that come later.
        let mut links = 0;
        for (n, raw) in text.lines().enumerate() {
            let t = raw.trim();
            if t.starts_with("[[links]]") {
                links += 1;
                file.link_lines.push(n + 1);
            } else if let Some(rest) = t.strip_prefix("[areas.") {
                let name = rest.split(']').next().unwrap_or("").trim().trim_matches('"');
                file.area_lines.entry(name.to_ascii_lowercase()).or_insert(n + 1);
            }
        }
        file.link_lines.resize(links.max(file.links.len()), 0);
        let fail = |line: Option<usize>, message: String| Err(LayoutError { line, message });
        if let Some(s) = file.scale.filter(|s| !SCALES.contains(s)) {
            let line = text.lines().position(|l| l.trim_start().starts_with("scale"));
            let (lo, hi) = (SCALES.start(), SCALES.end());
            return fail(line.map(|n| n + 1), format!("scale {s}: {lo} to {hi} pixels a tile"));
        }
        for (name, rule) in &file.areas {
            let line = file.area_lines.get(&name.to_ascii_lowercase()).copied();
            if let Some([x, y]) = rule.at.filter(|[x, y]| *x < 0 || *y < 0) {
                return fail(line, format!("{name}: at = [{x}, {y}]: tiles, not below 0"));
            }
            let far = i64::from(MAX_SHEET_SIDE);
            if let Some([x, y]) = rule.at.filter(|[x, y]| *x > far || *y > far) {
                return fail(
                    line,
                    format!("{name}: at = [{x}, {y}]: past {far} tiles, no sheet can show it"),
                );
            }
            if rule.at.is_some() && (rule.skip || rule.sheet == Some(false)) {
                return fail(line, format!("{name}: at places an area that is not on the sheet"));
            }
        }
        for (i, l) in file.links.iter().enumerate() {
            for (what, end) in [("from", &l.from), ("to", &l.to)] {
                if split_end(end).is_none() {
                    return fail(
                        Some(file.link_lines[i]).filter(|n| *n > 0),
                        format!("links {what} = \"{end}\": AREA:TAG, as \"q1rural:WP_GATE\""),
                    );
                }
            }
        }
        Ok(file)
    }

    fn rule(&self, resref: &str) -> Option<&AreaRule> {
        self.areas.iter().find(|(k, _)| k.eq_ignore_ascii_case(resref)).map(|(_, r)| r)
    }

    /// Checks the file against the module's areas, and adds its links to
    /// the graph (grade [`Grade::Manual`]; a link's ends are the place of
    /// a link with that tag where the graph has one, else the area's
    /// middle).
    pub fn apply(&self, graph: &mut Graph) -> Result<(), LayoutError> {
        let known = |name: &str| graph.areas.iter().any(|a| a.resref.eq_ignore_ascii_case(name));
        for name in self.areas.keys() {
            if !known(name) {
                let line = self.area_lines.get(&name.to_ascii_lowercase()).copied();
                let message = format!("{name}: the module has no such area");
                return Err(LayoutError { line, message });
            }
        }
        let mut added = Vec::new();
        for (i, l) in self.links.iter().enumerate() {
            let line = Some(self.link_lines[i]).filter(|n| *n > 0);
            let mut ends = Vec::new();
            for end in [&l.from, &l.to] {
                let (area, tag) = split_end(end).expect("checked in parse");
                let Some(a) = graph.areas.iter().find(|a| a.resref.eq_ignore_ascii_case(area))
                else {
                    let message = format!("links: \"{end}\": the module has no area {area}");
                    return Err(LayoutError { line, message });
                };
                let middle = (a.width as f32 * 5.0, a.height as f32 * 5.0);
                let at = graph
                    .links
                    .iter()
                    .find(|k| k.area == a.resref && k.tag.eq_ignore_ascii_case(tag))
                    .map(|k| (k.x, k.y))
                    .or_else(|| {
                        graph
                            .links
                            .iter()
                            .find(|k| {
                                k.to_area.as_deref() == Some(&a.resref)
                                    && k.to.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(tag))
                            })
                            .and_then(|k| k.to_x.zip(k.to_y))
                    })
                    .unwrap_or(middle);
                ends.push((a.resref.clone(), tag.to_string(), at));
            }
            let (to, from) = (ends.pop().expect("two ends"), ends.pop().expect("two ends"));
            added.push(Link {
                area: from.0,
                kind: "manual",
                index: i,
                tag: from.1,
                x: from.2.0,
                y: from.2.1,
                grade: Grade::Manual,
                to: Some(to.1),
                to_area: Some(to.0),
                to_x: Some(to.2.0),
                to_y: Some(to.2.1),
                candidates: Vec::new(),
                script: None,
                leaves_module: None,
            });
        }
        graph.counts.manual = added.len();
        graph.links.extend(added);
        graph.counts.unlinked = crate::unlinked(&graph.areas, &graph.links);
        Ok(())
    }
}

/// A rectangle of the sheet, in tiles.
#[derive(Debug, Clone, Copy, Default)]
struct Rect {
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}

fn overlaps(p: &Rect, q: &Rect) -> bool {
    p.x < q.x + q.w + GAP && q.x < p.x + p.w + GAP && p.y < q.y + q.h + GAP && q.y < p.y + p.h + GAP
}

/// Rounds half up, as the prototype's `Math.round`.
fn round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// The side of an area `w` by `h` tiles that the point (`x`, `y`) meters
/// is nearest, and whether it is near enough to be on the edge.
fn side_of(w: i64, h: i64, x: f64, y: f64) -> (Side, bool) {
    let d = |s: Side| match s {
        Side::West => x / TILE,
        Side::East => w as f64 - x / TILE,
        Side::South => y / TILE,
        Side::North => h as f64 - y / TILE,
    };
    let mut best = Side::ALL[0];
    for s in Side::ALL {
        if d(s) < d(best) {
            best = s;
        }
    }
    (best, d(best) <= NEAR)
}

/// A static transition between two areas of the sheet.
struct Edge {
    a: usize,
    b: usize,
    link: usize,
    side: Side,
    near: bool,
    /// Where it leaves `a` and where it arrives in `b` (meters).
    from: (f64, f64),
    to: (f64, f64),
}

/// The scale of a page's picture: a half more than the sheet's, down
/// where the area is so large that the picture passes [`PAGE_SIDE`].
fn page_scale(scale: u32, w: u32, h: u32) -> u32 {
    let side = w.max(h).max(1);
    (scale * 3 / 2).min(PAGE_SIDE / side / 4 * 4).max(4)
}

impl Layout {
    /// The layout of `graph` (with `file`'s links applied, see
    /// [`LayoutFile::apply`]) at `scale` pixels a tile (default: the
    /// file's, else [`DEFAULT_SCALE`]).
    pub fn new(graph: &Graph, file: &LayoutFile, scale: Option<u32>) -> Layout {
        let scale = scale.or(file.scale).unwrap_or(DEFAULT_SCALE);
        let scale = scale.clamp(*SCALES.start(), *SCALES.end());
        let n = graph.areas.len();
        let index: BTreeMap<&str, usize> =
            graph.areas.iter().enumerate().map(|(i, a)| (a.resref.as_str(), i)).collect();
        let rules: Vec<Option<&AreaRule>> =
            graph.areas.iter().map(|a| file.rule(&a.resref)).collect();
        let skipped: Vec<bool> = rules.iter().map(|r| r.is_some_and(|r| r.skip)).collect();

        // Which areas have a link. A guessed jump inside one area is a
        // script's own business (a trap, a cutscene), not a way of the map.
        // A skipped area's links are not in the map.
        let mut linked = vec![false; n];
        for l in &graph.links {
            let Some(&a) = index.get(l.area.as_str()) else { continue };
            let to = l.to_area.as_deref().and_then(|t| index.get(t).copied());
            if skipped[a] || to.is_some_and(|t| skipped[t]) {
                continue;
            }
            match (&l.to_area, to) {
                (Some(t), Some(t_at)) if *t != l.area => {
                    linked[a] = true;
                    linked[t_at] = true;
                }
                (Some(t), None) if *t != l.area => linked[a] = true,
                _ if l.grade != Grade::Static && l.to_area.as_ref() != Some(&l.area) => {
                    linked[a] = true;
                }
                _ => {}
            }
        }
        let role: Vec<Role> = (0..n)
            .map(|i| {
                if skipped[i] {
                    Role::Skipped
                } else if !linked[i] {
                    Role::Unlinked
                } else if rules[i].and_then(|r| r.sheet).unwrap_or(!graph.areas[i].interior) {
                    Role::Sheet
                } else {
                    Role::Page
                }
            })
            .collect();
        let rect: Vec<Rect> = graph
            .areas
            .iter()
            .map(|a| Rect { w: i64::from(a.width), h: i64::from(a.height), ..Rect::default() })
            .collect();
        let sheet: Vec<usize> = (0..n).filter(|&i| role[i] == Role::Sheet).collect();

        // The static transitions between two areas of the sheet.
        let mut edges = Vec::new();
        for &a in &sheet {
            for (li, l) in
                graph.links.iter().enumerate().filter(|(_, l)| l.area == graph.areas[a].resref)
            {
                let Some(&b) = l.to_area.as_deref().and_then(|t| index.get(t)) else { continue };
                if l.grade != Grade::Static || b == a || role[b] != Role::Sheet {
                    continue;
                }
                let (side, near) = side_of(rect[a].w, rect[a].h, f64::from(l.x), f64::from(l.y));
                edges.push(Edge {
                    a,
                    b,
                    link: li,
                    side,
                    near,
                    from: (f64::from(l.x), f64::from(l.y)),
                    to: (f64::from(l.to_x.unwrap_or(l.x)), f64::from(l.to_y.unwrap_or(l.y))),
                });
            }
        }

        // Where it goes: from the entry area when it is an exterior, else
        // the largest, edge transitions before the others, each group of
        // areas that link on its own.
        let mut at = rect.clone();
        let entry = |i: usize| graph.areas[i].resref.eq_ignore_ascii_case(&graph.entry);
        let mut todo: BTreeSet<usize> = sheet.iter().copied().collect();
        let mut components: Vec<Vec<usize>> = Vec::new();
        while let Some(root) =
            todo.iter().copied().min_by_key(|&i| (!entry(i), Reverse(rect[i].w * rect[i].h)))
        {
            at[root].x = 0;
            at[root].y = 0;
            todo.remove(&root);
            let mut placed = vec![root];
            let mut i = 0;
            while i < placed.len() {
                let a = placed[i];
                i += 1;
                let mut out: Vec<&Edge> =
                    edges.iter().filter(|e| e.a == a && todo.contains(&e.b)).collect();
                out.sort_by_key(|e| !e.near);
                // Out first, then back: `b` beside `a`, or `a`'s neighbor
                // whose edge leads here.
                let back = edges.iter().filter(|e| e.b == a);
                let moves = out
                    .into_iter()
                    .map(|e| (e.b, e.side, e.from, e.to))
                    .chain(back.map(|e| (e.a, e.side.opposite(), e.to, e.from)));
                for (b, side, here, there) in moves.collect::<Vec<_>>() {
                    if !todo.remove(&b) {
                        continue;
                    }
                    at[b] = beside(&at[a], &at[b], side, here, there, &placed, &at);
                    placed.push(b);
                }
            }
            components.push(placed);
        }
        // Groups with no link between them go side by side, the largest
        // first, level at the south; then y turned down, as pictures are.
        components.sort_by_key(|c| Reverse(c.len()));
        let span = |c: &[usize]| {
            let lo = c.iter().map(|&i| at[i].y).min().unwrap_or(0);
            let hi = c.iter().map(|&i| at[i].y + at[i].h).max().unwrap_or(0);
            (lo, hi - lo)
        };
        let top = components.iter().map(|c| span(c).1).max().unwrap_or(0);
        let mut left = 0;
        let mut out = at.clone();
        for c in &components {
            let x0 = c.iter().map(|&i| at[i].x).min().unwrap_or(0);
            let (y0, _) = span(c);
            for &i in c {
                out[i].x = at[i].x - x0 + left;
                out[i].y = top - (at[i].y - y0) - at[i].h;
            }
            left = c.iter().map(|&i| out[i].x + out[i].w).max().unwrap_or(left) + BETWEEN;
        }
        // The builder's own places.
        for &i in &sheet {
            if let Some([x, y]) = rules[i].and_then(|r| r.at) {
                out[i].x = x;
                out[i].y = y;
            }
        }
        let width = sheet.iter().map(|&i| out[i].x + out[i].w).max().unwrap_or(0);
        let height = sheet.iter().map(|&i| out[i].y + out[i].h).max().unwrap_or(0);

        // A transition fits where its destination really lies on that
        // side, and the way arrives at the edge that faces the one it
        // left by.
        let mut lines = Vec::new();
        for e in &edges {
            let (a, b) = (&out[e.a], &out[e.b]);
            let (dx, dy) = e.side.step();
            let want_x = a.x + dx * if dx > 0 { a.w + GAP } else { b.w + GAP };
            let want_y = a.y - dy * if dy > 0 { b.h + GAP } else { a.h + GAP };
            let (arrives, arrives_near) = side_of(b.w, b.h, e.to.0, e.to.1);
            let fits = e.near
                && arrives_near
                && arrives == e.side.opposite()
                && if dx != 0 { b.x == want_x } else { b.y == want_y };
            lines.push(Line {
                link: e.link,
                from: graph.areas[e.a].resref.clone(),
                to: graph.areas[e.b].resref.clone(),
                side: Some(e.side),
                fits,
            });
        }
        // A link from the file is a line too, and does not fit: it says
        // nothing of where the areas lie.
        for (li, l) in graph.links.iter().enumerate().filter(|(_, l)| l.grade == Grade::Manual) {
            let ends =
                (index.get(l.area.as_str()), l.to_area.as_deref().and_then(|t| index.get(t)));
            if let (Some(&a), Some(&b)) = ends
                && a != b
                && role[a] == Role::Sheet
                && role[b] == Role::Sheet
            {
                lines.push(Line {
                    link: li,
                    from: l.area.clone(),
                    to: graph.areas[b].resref.clone(),
                    side: None,
                    fits: false,
                });
            }
        }

        let mut sheet_scale = (scale / 2).max(1);
        let side = width.max(height) as u32;
        let sheet_lowered =
            side > 0 && u64::from(side) * u64::from(sheet_scale) > u64::from(MAX_SHEET_SIDE);
        if sheet_lowered {
            // At least a pixel a tile: a sheet wider than the limit then
            // (thousands of unlinked groups side by side) is said, not refused.
            sheet_scale = (MAX_SHEET_SIDE / side).max(1);
        }
        let areas = (0..n)
            .map(|i| {
                let a = &graph.areas[i];
                Place {
                    resref: a.resref.clone(),
                    role: role[i],
                    scale: match role[i] {
                        Role::Sheet => Some(scale),
                        Role::Page => Some(page_scale(scale, a.width, a.height)),
                        _ => None,
                    },
                    at: (role[i] == Role::Sheet).then(|| [out[i].x as u32, out[i].y as u32]),
                }
            })
            .collect();
        Layout {
            scale,
            sheet_scale,
            sheet_lowered,
            width: width as u32,
            height: height as u32,
            areas,
            lines,
        }
    }

    /// The lines that fit, and all of them.
    pub fn fitting(&self) -> (usize, usize) {
        (self.lines.iter().filter(|l| l.fits).count(), self.lines.len())
    }

    /// The stitched PNG's size in pixels.
    pub fn sheet_pixels(&self) -> (u32, u32) {
        (self.width * self.sheet_scale, self.height * self.sheet_scale)
    }

    /// The place of an area.
    pub fn place(&self, resref: &str) -> Option<&Place> {
        self.areas.iter().find(|p| p.resref == resref)
    }

    /// This layout as a layout file, for the builder to edit
    /// (`--write-layout`): every place on the sheet, the exceptions to the
    /// interior flag, the areas skipped, the links the file added.
    pub fn to_toml(&self, graph: &Graph) -> String {
        let mut s = String::from(
            "# The layout of the module map, written by `mgv map --write-layout`.\n\
             # at = [x, y]: an area's west and north edges, in tiles from the sheet's.\n\
             # sheet = false: a page (an exterior); sheet = true: on the sheet (an interior).\n\
             # skip = true: not in the map.\n",
        );
        s.push_str(&format!("scale = {}\n", self.scale));
        for (p, a) in self.areas.iter().zip(&graph.areas) {
            let mut lines = Vec::new();
            match p.role {
                Role::Sheet => {
                    let [x, y] = p.at.unwrap_or_default();
                    lines.push(format!("at = [{x}, {y}]"));
                    if a.interior {
                        lines.push("sheet = true".into());
                    }
                }
                Role::Page if !a.interior => lines.push("sheet = false".into()),
                Role::Skipped => lines.push("skip = true".into()),
                _ => {}
            }
            if !lines.is_empty() {
                s.push_str(&format!("\n[areas.{}]\n{}\n", toml_key(&p.resref), lines.join("\n")));
            }
        }
        for l in graph.links.iter().filter(|l| l.grade == Grade::Manual) {
            let to = (l.to_area.as_deref().unwrap_or(""), l.to.as_deref().unwrap_or(""));
            s.push_str(&format!(
                "\n[[links]]\nfrom = \"{}:{}\"\nto = \"{}:{}\"\n",
                l.area, l.tag, to.0, to.1
            ));
        }
        s
    }
}

/// A table name: bare where TOML allows it, else quoted.
fn toml_key(name: &str) -> String {
    let bare =
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare { name.to_string() } else { format!("\"{}\"", name.replace('"', "\\\"")) }
}

/// Where `b` goes beside `a` on `side`: the two ends of the transition
/// level with each other along the edge (so a road goes straight across
/// the gap), then farther out while it lies on a placed area.
fn beside(
    a: &Rect,
    b: &Rect,
    side: Side,
    here: (f64, f64),
    there: (f64, f64),
    placed: &[usize],
    all: &[Rect],
) -> Rect {
    let mut p = Rect {
        x: a.x + round((here.0 - there.0) / TILE),
        y: a.y + round((here.1 - there.1) / TILE),
        ..*b
    };
    match side {
        Side::East => p.x = a.x + a.w + GAP,
        Side::West => p.x = a.x - b.w - GAP,
        Side::North => p.y = a.y + a.h + GAP,
        Side::South => p.y = a.y - b.h - GAP,
    }
    let (dx, dy) = side.step();
    while placed.iter().any(|&q| overlaps(&p, &all[q])) {
        p.x += dx;
        p.y += dy;
    }
    p
}

#[cfg(test)]
mod tests;
