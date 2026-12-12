//! The module map (docs/module-map-proposal.md): a module's areas and the
//! links between them, read as the game reads them.
//!
//! A door or trigger with a `LinkedTo` leads where Moonglow Toolset's
//! `mg_edit::transition` says the game takes it (a door by its tag for
//! `LinkedToFlags` 1, else a waypoint; among one tag the object loaded
//! last). A door, trigger or placeable without one whose script calls a
//! jump function is a scripted link, graded by what its text names
//! ([`Grade`]).

pub mod bundle;
pub mod layout;
pub mod scan;
pub mod sheet;

use std::collections::{BTreeMap, BTreeSet};

use mg_core::{LocString, ResRef, ResType};
use mg_edit::transition::{self, Linked, Placed};
use mg_gff::Struct;
use mg_resman::ResKey;
use mg_rules::{GameData, ObjectKind};
use serde::Serialize;

/// What the map reads a module through: its resources as the game loads
/// them (the module over its haks over the game), and its text.
pub trait Source {
    /// A resource's bytes, if any layer has it.
    fn get(&self, key: &ResKey) -> Option<Vec<u8>>;
    /// A localized string's text (a name).
    fn text(&self, s: &LocString) -> String;
    /// Game bytes (a tag, a script) as text.
    fn decode(&self, bytes: &[u8]) -> String;
    /// A script's source, if the module or a hak has it. The game's own
    /// scripts are generic (a henchman jumping to its master), and their
    /// jumps are not the module's ways between areas.
    fn script(&self, name: ResRef) -> Option<Vec<u8>> {
        self.get(&ResKey::new(name, ResType::NSS))
    }
}

impl Source for GameData {
    fn get(&self, key: &ResKey) -> Option<Vec<u8>> {
        self.resman.get(key).ok().map(|d| d.into_owned())
    }

    fn text(&self, s: &LocString) -> String {
        self.locstring(s).unwrap_or_default()
    }

    fn decode(&self, bytes: &[u8]) -> String {
        self.text_codepage().decode(bytes).into_owned()
    }

    fn script(&self, name: ResRef) -> Option<Vec<u8>> {
        let key = ResKey::new(name, ResType::NSS);
        let layer = self.resman.find(&key)?;
        if self.resman.layers()[layer].is_stock() {
            return None;
        }
        self.resman.get_in(layer, &key).ok().map(|d| d.into_owned())
    }
}

/// Why a module's map cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum MapError {
    #[error("the module has no module.ifo")]
    NoInfo,
    #[error("module.ifo: {0}")]
    BadInfo(String),
}

/// An area of the module.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Area {
    pub resref: String,
    pub name: String,
    pub tag: String,
    pub tileset: String,
    /// Tiles west to east and south to north.
    pub width: u32,
    pub height: u32,
    /// The ARE's `Flags`: 1 interior, 2 underground, 4 natural.
    pub interior: bool,
    pub underground: bool,
    pub natural: bool,
}

/// How sure the map is of where a link leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    /// `LinkedTo` leads to an object the game loads.
    Static,
    /// `LinkedTo` names a tag no door or waypoint the game loads has.
    Dangling,
    /// A script jumps, and its strings name objects in exactly one area
    /// (another area where there are any).
    Guessed,
    /// A script jumps, and its text does not give one area.
    Unknown,
    /// The builder's layout file says it (`[[links]]`).
    Manual,
}

/// A way from one place to another: a door, a trigger, or a placeable
/// with a script that jumps.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    /// The area it is in, and its place there (meters).
    pub area: String,
    pub kind: &'static str,
    /// Its place in its GIT list (with `kind`, the object's address).
    pub index: usize,
    pub tag: String,
    pub x: f32,
    pub y: f32,
    pub grade: Grade,
    /// The tag it leads to (`LinkedTo`, or a guess's string).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Where it leads: the area and the place of the object there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_area: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_x: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_y: Option<f32>,
    /// The areas holding an object of the tag, where more than one does
    /// (for a static link the game takes the first; for a scripted one
    /// the text does not say which).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
    /// The script that jumps (a scripted link).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// The module a `StartNewModule` call names (empty: not as a string).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaves_module: Option<String>,
}

/// The counts of a graph.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub areas: usize,
    pub exteriors: usize,
    pub static_doors: usize,
    pub static_triggers: usize,
    pub dangling: usize,
    pub guessed: usize,
    pub unknown: usize,
    /// Links the layout file adds.
    pub manual: usize,
    /// Links whose tag more than one area's object has.
    pub shared_tags: usize,
    /// Areas no link leads from or to.
    pub unlinked: usize,
}

/// A module's areas and links, in the module's order of areas.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Graph {
    /// The module's name and tag, and the area a new player enters.
    pub name: String,
    pub tag: String,
    pub entry: String,
    pub areas: Vec<Area>,
    pub links: Vec<Link>,
    /// Areas of the module's list that could not be read, with why.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub unread: BTreeMap<String, String>,
    pub counts: Counts,
}

/// What graph.json and graph.js hold: the graph, the layout and (in a web
/// bundle) the pictures.
#[derive(Debug, Serialize)]
pub struct Data<'a> {
    #[serde(flatten)]
    graph: &'a Graph,
    layout: &'a layout::Layout,
    #[serde(skip_serializing_if = "Option::is_none")]
    pictures: Option<&'a bundle::Pictures>,
}

impl Data<'_> {
    /// As indented JSON (graph.json).
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("a graph serializes");
        s.push('\n');
        s
    }

    /// As the script the page reads (graph.js).
    pub fn to_js(&self) -> String {
        format!(
            "window.MODULE_MAP = {};\n",
            serde_json::to_string(self).expect("a graph serializes")
        )
    }
}

/// A placed object any link can name: doors, triggers and waypoints for
/// `LinkedTo`, those and placeables for a script's strings.
struct Placement {
    area: usize,
    kind: ObjectKind,
    index: usize,
    tag: Vec<u8>,
    tag_text: String,
    x: f32,
    y: f32,
    scripts: Vec<Vec<u8>>,
}

/// The scripts of an object that can move whoever uses it.
fn script_fields(kind: ObjectKind) -> &'static [&'static str] {
    match kind {
        ObjectKind::Door => &["OnClick", "OnOpen", "OnFailToOpen"],
        ObjectKind::Trigger => &["OnClick", "ScriptOnEnter"],
        ObjectKind::Placeable => &["OnUsed"],
        _ => &[],
    }
}

fn kind_name(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Door => "door",
        ObjectKind::Trigger => "trigger",
        ObjectKind::Placeable => "placeable",
        _ => "waypoint",
    }
}

fn gff(src: &dyn Source, name: ResRef, t: ResType) -> Result<Struct, String> {
    let ext = t.extension().unwrap_or("?");
    let data = src.get(&ResKey::new(name, t)).ok_or_else(|| format!("no {ext}"))?;
    mg_gff::Gff::read(&data).map(|g| g.root).map_err(|e| format!("{ext}: {e}"))
}

impl Graph {
    /// Reads the module `src` holds: its list of areas, each area's ARE and
    /// GIT, and the scripts of its doors, triggers and placeables.
    pub fn read(src: &dyn Source) -> Result<Graph, MapError> {
        let module = ResRef::from_str("module").expect("a resref");
        let ifo = match gff(src, module, ResType::IFO) {
            Ok(s) => s,
            Err(e) if e == "no ifo" => return Err(MapError::NoInfo),
            Err(e) => return Err(MapError::BadInfo(e)),
        };
        let text = |s: &Struct, label: &str| src.decode(s.string(label).unwrap_or_default());
        let name_of = |s: &Struct, label: &str| s.locstring(label).map(|l| src.text(l));
        let order: Vec<ResRef> = ifo
            .list("Mod_Area_list")
            .unwrap_or(&[])
            .iter()
            .filter_map(|a| a.resref("Area_Name"))
            .collect();

        let mut areas = Vec::new();
        let mut loaded = Vec::new();
        let mut unread = BTreeMap::new();
        let mut placed: Vec<Placement> = Vec::new();
        let mut linked: Vec<Linked> = Vec::new();
        let mut by_object: BTreeMap<Placed, usize> = BTreeMap::new();
        for &resref in &order {
            if loaded.contains(&resref) {
                continue;
            }
            let (are, git) = match (gff(src, resref, ResType::ARE), gff(src, resref, ResType::GIT))
            {
                (Ok(a), Ok(g)) => (a, g),
                (Err(e), _) | (_, Err(e)) => {
                    unread.insert(resref.to_string(), e);
                    continue;
                }
            };
            let flags = are.integer("Flags").unwrap_or(0);
            let dim = |l| are.integer(l).unwrap_or(0).clamp(0, 1024) as u32;
            let at = areas.len();
            areas.push(Area {
                resref: resref.to_string(),
                name: name_of(&are, "Name").unwrap_or_default(),
                tag: text(&are, "Tag"),
                tileset: are.resref("Tileset").map(|r| r.to_string()).unwrap_or_default(),
                width: dim("Width"),
                height: dim("Height"),
                interior: flags & 1 != 0,
                underground: flags & 2 != 0,
                natural: flags & 4 != 0,
            });
            loaded.push(resref);
            linked.extend(transition::linked_in(resref, &git));
            for kind in
                [ObjectKind::Door, ObjectKind::Trigger, ObjectKind::Waypoint, ObjectKind::Placeable]
            {
                for (index, s) in git.list(kind.list()).unwrap_or(&[]).iter().enumerate() {
                    let f = |l| s.float(l).unwrap_or(0.0);
                    let (x, y) = match kind {
                        ObjectKind::Trigger => {
                            let p = transition::waypoint_position(s);
                            (p[0], p[1])
                        }
                        ObjectKind::Waypoint => (f("XPosition"), f("YPosition")),
                        _ => (f("X"), f("Y")),
                    };
                    let scripts = script_fields(kind)
                        .iter()
                        .filter_map(|l| s.resref(l).filter(|r| !r.is_empty()))
                        .map(|r| r.as_bytes().to_vec())
                        .collect();
                    let tag = s.string("Tag").unwrap_or_default().to_vec();
                    by_object.insert(Placed::new(resref, kind, index), placed.len());
                    placed.push(Placement {
                        area: at,
                        kind,
                        index,
                        tag_text: src.decode(&tag),
                        tag,
                        x: if x.is_finite() { x } else { 0.0 },
                        y: if y.is_finite() { y } else { 0.0 },
                        scripts,
                    });
                }
            }
        }

        let place = |p: &Placed| by_object.get(p).map(|&i| &placed[i]);
        let mut links = Vec::new();
        let mut counts = Counts::default();
        // Static links: as the game resolves them.
        for l in linked.iter().filter(|l| l.leads()) {
            let Some(from) = place(&l.object) else { continue };
            let hits = transition::destinations(&l.linked, l.flags, &linked, &loaded, &[l.object]);
            let dest = transition::destination(&l.linked, l.flags, &linked, &loaded, &[l.object]);
            let mut candidates: Vec<String> = Vec::new();
            for h in &hits {
                let a = h.object.area.to_string();
                if !candidates.contains(&a) {
                    candidates.push(a);
                }
            }
            if candidates.len() < 2 {
                candidates.clear();
            } else {
                counts.shared_tags += 1;
            }
            let to = dest.and_then(|d| place(&d.object));
            let grade = if to.is_some() { Grade::Static } else { Grade::Dangling };
            match (grade, l.object.kind) {
                (Grade::Static, ObjectKind::Door) => counts.static_doors += 1,
                (Grade::Static, _) => counts.static_triggers += 1,
                _ => counts.dangling += 1,
            }
            links.push(Link {
                area: areas[from.area].resref.clone(),
                kind: kind_name(from.kind),
                index: from.index,
                tag: from.tag_text.clone(),
                x: from.x,
                y: from.y,
                grade,
                to: Some(src.decode(&l.linked)),
                to_area: to.map(|t| areas[t.area].resref.clone()),
                to_x: to.map(|t| t.x),
                to_y: to.map(|t| t.y),
                candidates,
                script: None,
                leaves_module: None,
            });
        }

        // Scripted links: an object without `LinkedTo` whose script jumps.
        let mut sources: BTreeMap<Vec<u8>, scan::Scanned> = BTreeMap::new();
        let leads: BTreeSet<usize> = linked
            .iter()
            .filter(|l| l.leads())
            .filter_map(|l| by_object.get(&l.object).copied())
            .collect();
        for (i, o) in placed.iter().enumerate() {
            if leads.contains(&i) {
                continue;
            }
            for script in &o.scripts {
                let scanned = sources.entry(script.clone()).or_insert_with(|| {
                    ResRef::from_bytes(script)
                        .ok()
                        .and_then(|r| src.script(r))
                        .map(|t| scan::scan(&src.decode(&t)))
                        .unwrap_or_default()
                });
                if !scanned.jumps {
                    continue;
                }
                let hits: Vec<&Placement> = placed
                    .iter()
                    .enumerate()
                    .filter(|(j, p)| {
                        *j != i && !p.tag.is_empty() && scanned.strings.contains(&p.tag_text)
                    })
                    .map(|(_, p)| p)
                    .collect();
                let far: Vec<&Placement> =
                    hits.iter().copied().filter(|h| h.area != o.area).collect();
                let pick = if far.is_empty() { hits } else { far };
                let mut in_areas: Vec<usize> = pick.iter().map(|p| p.area).collect();
                in_areas.sort_unstable();
                in_areas.dedup();
                let mut link = Link {
                    area: areas[o.area].resref.clone(),
                    kind: kind_name(o.kind),
                    index: o.index,
                    tag: o.tag_text.clone(),
                    x: o.x,
                    y: o.y,
                    grade: Grade::Unknown,
                    to: None,
                    to_area: None,
                    to_x: None,
                    to_y: None,
                    candidates: Vec::new(),
                    script: Some(src.decode(script)),
                    leaves_module: scanned.leaves_module.clone(),
                };
                if in_areas.len() == 1 {
                    // The one the game loads last, as for a tag's pick.
                    let hit = pick[pick.len() - 1];
                    link.grade = Grade::Guessed;
                    link.to = Some(hit.tag_text.clone());
                    link.to_area = Some(areas[hit.area].resref.clone());
                    link.to_x = Some(hit.x);
                    link.to_y = Some(hit.y);
                    counts.guessed += 1;
                } else {
                    link.candidates = in_areas.iter().map(|a| areas[*a].resref.clone()).collect();
                    counts.unknown += 1;
                }
                links.push(link);
                break;
            }
        }

        counts.areas = areas.len();
        counts.exteriors = areas.iter().filter(|a| !a.interior).count();
        counts.unlinked = unlinked(&areas, &links);
        Ok(Graph {
            name: name_of(&ifo, "Mod_Name").unwrap_or_default(),
            tag: text(&ifo, "Mod_Tag"),
            entry: ifo.resref("Mod_Entry_Area").map(|r| r.to_string()).unwrap_or_default(),
            areas,
            links,
            unread,
            counts,
        })
    }

    /// The graph as JSON: the same graph gives the same bytes.
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("a graph serializes");
        s.push('\n');
        s
    }

    /// The graph and its layout as JSON (graph.json): the same input gives
    /// the same bytes.
    pub fn to_json_with(&self, layout: &layout::Layout) -> String {
        self.data(layout, None).to_json()
    }

    /// The graph, its layout and, in a web bundle, each drawn area's
    /// levels: what graph.json and graph.js hold.
    pub fn data<'a>(
        &'a self,
        layout: &'a layout::Layout,
        pictures: Option<&'a bundle::Pictures>,
    ) -> Data<'a> {
        Data { graph: self, layout, pictures }
    }

    /// The area of `resref`, if the graph has it.
    pub fn area(&self, resref: &str) -> Option<&Area> {
        self.areas.iter().find(|a| a.resref == resref)
    }
}

/// How many areas no link leads from or to (a link inside one area does
/// not count).
pub(crate) fn unlinked(areas: &[Area], links: &[Link]) -> usize {
    areas
        .iter()
        .filter(|a| {
            !links.iter().any(|l| {
                (l.area == a.resref || l.to_area.as_ref() == Some(&a.resref))
                    && l.to_area.as_ref() != Some(&l.area)
            })
        })
        .count()
}

#[cfg(test)]
mod tests;
