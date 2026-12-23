//! Galleries: many models rendered to thumbnails, with an HTML index and a
//! JSON manifest.
//!
//! What goes in: models whose names match a pattern, the models a 2DA
//! names (`placeables.2da`, `appearance.2da` as creatures,
//! `visualeffects.2da`, the door tables), every model of a hak, module or
//! ERF, or every model file in a folder. Each is rendered as the command
//! line's `mgv render` renders it, on one GPU device, in order.
//!
//! The output is deterministic (same inputs, same bytes: no dates), and
//! re-running skips items whose inputs have not changed ([`input_hash`]):
//! what is drawn (the model or the creature's parts, their supermodels and
//! textures), the picture's settings, and what draws it ([`Drawn::of`]: the
//! viewer, the toolset, the game's build and the GPU's driver).
//! [`Options::verify`] draws the kept pictures again to prove the key.

mod html;
pub mod sheet;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::Vec3;
use mg_core::ResType;
use mg_image::Rgba;
use mg_mdl::NodeKind;
use mg_render::Gpu;
use mg_resman::ResKey;
use mgv_library::Library;
use mgv_stage::headless::{self, Shot};
use mgv_stage::subject::{self, CreatureLook};
use mgv_stage::{OrbitCamera, Stage, Viewport, render};
use serde_json::{Value, json};
use thiserror::Error;

pub use html::index_html;

#[derive(Debug, Error)]
pub enum GalleryError {
    #[error("{0}")]
    Source(String),
    #[error("{path}: {message}")]
    Io { path: PathBuf, message: String },
}

fn io(path: &Path, e: std::io::Error) -> GalleryError {
    GalleryError::Io { path: path.to_path_buf(), message: e.to_string() }
}

/// What a gallery shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Model names matching a pattern (`*`, `?`), e.g. `plc_*`.
    Pattern(String),
    /// The models a 2DA names.
    Table(Table),
    /// Every model in a hak, module or ERF.
    Archive(PathBuf),
    /// Every model file in a folder.
    Folder(PathBuf),
    /// The items a list names ([`list_items`]): a text file, a line each,
    /// or an earlier gallery's `manifest.json`, its cameras kept.
    List(PathBuf),
}

/// The 2DAs a gallery can follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    /// `placeables.2da` `ModelName`.
    Placeables,
    /// `appearance.2da`: each row as a creature (part-based bodies bare).
    Appearance,
    /// `visualeffects.2da`: each row's first model.
    VisualEffects,
    /// `genericdoors.2da` and `doortypes.2da`.
    Doors,
}

impl Table {
    pub fn parse(s: &str) -> Option<Table> {
        match s.trim_end_matches(".2da").to_ascii_lowercase().as_str() {
            "placeables" => Some(Table::Placeables),
            "appearance" => Some(Table::Appearance),
            "visualeffects" => Some(Table::VisualEffects),
            "doors" | "doortypes" | "genericdoors" => Some(Table::Doors),
            _ => None,
        }
    }
}

impl Source {
    /// From the command line: `2da:NAME`, `hak:FILE`, `folder:DIR`,
    /// `pattern:TEXT`, `list:FILE`, or, without a prefix, a folder or archive that
    /// exists, a 2DA's name, else a pattern.
    pub fn parse(s: &str) -> Result<Source, GalleryError> {
        if let Some((kind, rest)) = s.split_once(':')
            && kind.len() > 1
        {
            return match kind {
                "2da" => Table::parse(rest).map(Source::Table).ok_or_else(|| {
                    GalleryError::Source(format!(
                        "{rest}: tables are placeables, appearance, visualeffects and doors"
                    ))
                }),
                "hak" | "mod" | "erf" | "archive" => Ok(Source::Archive(rest.into())),
                "folder" | "dir" => Ok(Source::Folder(rest.into())),
                "pattern" => Ok(Source::Pattern(rest.into())),
                "list" => Ok(Source::List(rest.into())),
                k => Err(GalleryError::Source(format!(
                    "{k}: use 2da:, hak:, folder:, pattern: or list:"
                ))),
            };
        }
        let p = Path::new(s);
        if p.is_dir() {
            return Ok(Source::Folder(p.into()));
        }
        if p.is_file() {
            return Ok(Source::Archive(p.into()));
        }
        if let Some(t) = Table::parse(s) {
            return Ok(Source::Table(t));
        }
        Ok(Source::Pattern(s.into()))
    }
}

/// What one item renders.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// A model by resource name.
    Model(String),
    /// A model file.
    File(PathBuf),
    /// A creature by appearance row.
    Creature(CreatureLook),
    /// A blueprint (UTC, UTI, UTP, UTD): a file, or a resource name with
    /// its type (`nw_chicken.utc`).
    Blueprint(String),
}

impl What {
    /// As a list names it (`mgv render`'s input): a model's or blueprint's
    /// name, a file's path, `appearance:ROW`.
    pub fn input(&self) -> String {
        match self {
            What::Model(n) | What::Blueprint(n) => n.clone(),
            What::File(p) => p.display().to_string(),
            What::Creature(look) => format!("appearance:{}", look.appearance),
        }
    }
}

/// Where an item's camera looks from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Frame {
    /// Framed to what is drawn, as `mgv render` frames it.
    #[default]
    Subject,
    /// Framed on a box (corners, meters), from the shot's angle and the
    /// subject's front: the same box, the same distance whatever is drawn.
    Box(Vec3, Vec3),
    /// This camera, as an earlier gallery's manifest recorded it.
    Camera(OrbitCamera),
}

/// One picture of a gallery.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Unique; names the image file.
    pub id: String,
    pub label: String,
    /// A heading it goes under (a 2DA row's label, say).
    pub group: Option<String>,
    pub what: What,
    pub frame: Frame,
}

/// `*` (any run) and `?` (one character) matching, case-insensitive.
pub fn matches(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some(b'*'), _) => go(&p[1..], n) || (!n.is_empty() && go(p, &n[1..])),
            (Some(b'?'), Some(_)) => go(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => go(&p[1..], &n[1..]),
            _ => false,
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

fn cell(t: &mg_2da::TwoDa, row: usize, col: &str) -> Option<String> {
    t.get(row, col).filter(|v| !v.is_empty() && *v != "****").map(str::to_string)
}

/// The items of a source.
pub fn select(lib: &mut Library, source: &Source) -> Result<Vec<Item>, GalleryError> {
    let model_item = |name: &str| Item {
        id: name.to_ascii_lowercase(),
        label: name.to_ascii_lowercase(),
        group: None,
        what: What::Model(name.to_ascii_lowercase()),
        frame: Frame::Subject,
    };
    match source {
        Source::Pattern(p) => Ok(lib
            .resman()
            .list(ResType::MDL)
            .into_iter()
            .map(|r| r.to_lowercase().to_string())
            .filter(|n| matches(p, n))
            .map(|n| model_item(&n))
            .collect()),
        Source::Folder(dir) => {
            lib.add_folder(dir);
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
                .map_err(|e| io(dir, e))?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdl")))
                .collect();
            files.sort();
            Ok(files
                .into_iter()
                .map(|p| {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    Item {
                        id: stem.clone(),
                        label: stem,
                        group: None,
                        what: What::File(p),
                        frame: Frame::Subject,
                    }
                })
                .collect())
        }
        Source::Archive(path) => {
            lib.add_archive(path).map_err(|e| GalleryError::Source(e.to_string()))?;
            let label = format!("archive:{}", path.display());
            let layer =
                lib.resman().layers().iter().find(|l| l.label == label).ok_or_else(|| {
                    GalleryError::Source(format!("{}: not added", path.display()))
                })?;
            let mut names: Vec<String> = layer
                .container
                .keys()
                .filter(|k| k.restype == ResType::MDL)
                .map(|k| k.resref.to_lowercase().to_string())
                .collect();
            names.sort();
            Ok(names.iter().map(|n| model_item(n)).collect())
        }
        Source::Table(t) => table_items(lib, *t),
        Source::List(path) => list_items(path),
    }
}

fn table_items(lib: &Library, t: Table) -> Result<Vec<Item>, GalleryError> {
    let game = lib.game();
    let open = |name: &str| game.table(name).map_err(|e| GalleryError::Source(e.to_string()));
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    match t {
        Table::Placeables => {
            let tb = open("placeables")?;
            for row in 0..tb.len() {
                let Some(model) = cell(&tb, row, "ModelName") else { continue };
                let label = cell(&tb, row, "Label").unwrap_or_else(|| model.clone());
                out.push(Item {
                    id: format!("{row:05}_{}", model.to_ascii_lowercase()),
                    label: format!("{row}: {label}"),
                    group: None,
                    what: What::Model(model.to_ascii_lowercase()),
                    frame: Frame::Subject,
                });
            }
        }
        Table::Appearance => {
            let tb = open("appearance")?;
            for row in 0..tb.len().min(u16::MAX as usize) {
                let Some(race) = cell(&tb, row, "RACE") else { continue };
                let label = cell(&tb, row, "LABEL").unwrap_or_else(|| race.clone());
                out.push(Item {
                    id: format!("{row:05}_{}", race.to_ascii_lowercase()),
                    label: format!("{row}: {label}"),
                    group: None,
                    what: What::Creature(CreatureLook::new(row as u16)),
                    frame: Frame::Subject,
                });
            }
        }
        Table::VisualEffects => {
            let tb = open("visualeffects")?;
            let columns = [
                "Imp_Impact_Node",
                "Imp_HeadCon_Node",
                "Imp_Root_M_Node",
                "Imp_Root_S_Node",
                "Imp_Root_L_Node",
                "Imp_Root_H_Node",
            ];
            for row in 0..tb.len() {
                let Some(model) = columns.iter().find_map(|c| cell(&tb, row, c)) else { continue };
                let label = cell(&tb, row, "Label").unwrap_or_else(|| model.clone());
                out.push(Item {
                    id: format!("{row:05}_{}", model.to_ascii_lowercase()),
                    label: format!("{row}: {label}"),
                    group: cell(&tb, row, "Type_FD"),
                    what: What::Model(model.to_ascii_lowercase()),
                    frame: Frame::Subject,
                });
            }
        }
        Table::Doors => {
            for (table, col) in [("genericdoors", "ModelName"), ("doortypes", "Model")] {
                let tb = open(table)?;
                for row in 0..tb.len() {
                    let Some(model) = cell(&tb, row, col) else { continue };
                    if !seen.insert(model.to_ascii_lowercase()) {
                        continue;
                    }
                    let label = cell(&tb, row, "Label").unwrap_or_else(|| model.clone());
                    out.push(Item {
                        id: format!("{table}_{row:05}_{}", model.to_ascii_lowercase()),
                        label: format!("{label} ({table} {row})"),
                        group: Some(table.into()),
                        what: What::Model(model.to_ascii_lowercase()),
                        frame: Frame::Subject,
                    });
                }
            }
        }
    }
    // Rows naming models the game does not have (reserved rows) are not
    // pictures.
    out.retain(|i| match &i.what {
        What::Model(n) => ResKey::parse(n, ResType::MDL).is_some_and(|k| lib.resman().contains(&k)),
        _ => true,
    });
    Ok(out)
}

/// How a gallery is made.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub shot: Shot,
    /// The animation to play on each subject, or its own default.
    pub animation: Option<String>,
    pub out: PathBuf,
    pub title: String,
    /// Skip items whose inputs have not changed since the last run.
    pub incremental: bool,
    /// Draw again the pictures [`Options::incremental`] would keep, and say
    /// which came out different ([`Run::stale`]): a key that missed an
    /// input. Their new pictures replace the old.
    pub verify: bool,
}

/// What draws a gallery's pictures besides their inputs: the viewer's and
/// the toolset's builds, the game's build and the GPU's driver. Part of
/// every item's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn(String);

impl Drawn {
    pub fn of(lib: &Library, gpu: &Gpu) -> Drawn {
        let a = gpu.device.adapter_info();
        Drawn(format!(
            "viewer {} toolset {} game {} gpu {} {:x}:{:x} {:?} driver {} {} {:?}",
            env!("CARGO_PKG_VERSION"),
            env!("MGV_TOOLSET_REV"),
            lib.game_build().as_deref().unwrap_or("none"),
            a.name,
            a.vendor,
            a.device,
            a.device_type,
            a.driver,
            a.driver_info,
            a.backend,
        ))
    }

    /// As given (tests).
    pub fn new(text: &str) -> Drawn {
        Drawn(text.into())
    }
}

/// The items of a list. A `.json` file is an earlier gallery's manifest:
/// each item's input, id, label and group, and its camera, so the pictures
/// are taken from where that gallery's were. Any other file is text, an
/// item a line: what `mgv render` takes (a model's name, a blueprint's
/// `name.utc`, a file, `appearance:ROW`), then optionally a box to frame
/// it on, six numbers (`min x y z`, `max x y z`, meters). Empty lines and
/// lines starting with `#` are skipped. Ids are the inputs' names, made
/// safe for a file name and unique in order.
pub fn list_items(path: &Path) -> Result<Vec<Item>, GalleryError> {
    let text = std::fs::read_to_string(path).map_err(|e| io(path, e))?;
    let bad = |line: usize, why: String| {
        GalleryError::Source(format!("{}:{line}: {why}", path.display()))
    };
    let mut ids = std::collections::HashSet::new();
    let mut unique = |name: &str| {
        let base = safe_id(name);
        let mut id = base.clone();
        let mut n = 1;
        while !ids.insert(id.clone()) {
            n += 1;
            id = format!("{base}_{n}");
        }
        id
    };
    let mut out = Vec::new();
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        let v: Value = serde_json::from_str(&text).map_err(|e| bad(e.line(), e.to_string()))?;
        let entries = v["items"].as_array().ok_or_else(|| bad(1, "no items".into()))?;
        for (i, e) in entries.iter().enumerate() {
            let at = |why: &str| bad(1, format!("item {i}: {why}"));
            let input = e["input"]
                .as_str()
                .ok_or_else(|| at("no input (a manifest from before Moonglow Viewer 0.7)"))?;
            let what = what_of(input).map_err(|w| at(&w))?;
            let frame = match camera_of(&e["camera"]) {
                Some(c) => Frame::Camera(c),
                None => Frame::Subject,
            };
            let id = unique(e["id"].as_str().unwrap_or(input));
            let label = e["label"].as_str().unwrap_or(input).to_string();
            let group = e["group"].as_str().map(str::to_string);
            out.push(Item { id, label, group, what, frame });
        }
        return Ok(out);
    }
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (input, frame) = split_box(line).map_err(|w| bad(n + 1, w))?;
        let what = what_of(input).map_err(|w| bad(n + 1, w))?;
        let name = match &what {
            What::File(p) => p.file_stem().map(|s| s.to_string_lossy().into_owned()),
            What::Creature(look) => Some(format!("appearance_{}", look.appearance)),
            _ => None,
        };
        let id = unique(name.as_deref().unwrap_or(input));
        out.push(Item { id, label: input.to_string(), group: None, what, frame });
    }
    Ok(out)
}

/// A list line's input and its box, if it ends in six numbers.
fn split_box(line: &str) -> Result<(&str, Frame), String> {
    let mut rest = line.trim_end();
    let mut v = [0f32; 6];
    for i in (0..6).rev() {
        let (head, last) = rest.rsplit_once(char::is_whitespace).unwrap_or(("", rest));
        match last.parse::<f32>() {
            Ok(x) => v[i] = x,
            Err(_) if i == 5 => return Ok((line, Frame::Subject)),
            Err(_) => return Err("a box takes six numbers: min x y z, max x y z".into()),
        }
        rest = head.trim_end();
    }
    let (lo, hi) = (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]));
    if rest.is_empty() {
        return Err("nothing to frame".into());
    }
    if !lo.is_finite() || !hi.is_finite() || lo.cmpgt(hi).any() {
        return Err("a box's min must be finite and no greater than its max".into());
    }
    Ok((rest, Frame::Box(lo, hi)))
}

/// What a list's input names.
fn what_of(input: &str) -> Result<What, String> {
    if let Some(row) = input.strip_prefix("appearance:") {
        let row = row.parse().map_err(|_| format!("{input}: appearance:ROW takes a row number"))?;
        return Ok(What::Creature(CreatureLook::new(row)));
    }
    let blueprint = |ext: &str| ["utc", "uti", "utp", "utd"].contains(&ext);
    let ext = Path::new(input).extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
    if Path::new(input).is_file() {
        return Ok(match ext {
            Some(e) if blueprint(&e) => What::Blueprint(input.into()),
            _ => What::File(input.into()),
        });
    }
    match ext.as_deref() {
        None => Ok(What::Model(input.to_ascii_lowercase())),
        Some("mdl") => Ok(What::Model(input[..input.len() - 4].to_ascii_lowercase())),
        Some(e) if blueprint(e) => Ok(What::Blueprint(input.to_ascii_lowercase())),
        Some(_) => Err(format!("{input}: a model, a blueprint, a file or appearance:ROW")),
    }
}

/// A name made safe for `images/ID.png`.
fn safe_id(name: &str) -> String {
    let id: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    if id.is_empty() { "item".into() } else { id }
}

/// A camera as the manifest records it.
fn camera_json(c: &OrbitCamera) -> Value {
    json!({
        "target": [c.target.x, c.target.y, c.target.z],
        "distance": c.distance,
        "yaw": c.yaw,
        "pitch": c.pitch,
        "fov_y": c.fov_y,
        "front": c.front,
    })
}

/// A camera from the manifest; `None` unless whole and finite.
fn camera_of(v: &Value) -> Option<OrbitCamera> {
    let f = |k: &str| v[k].as_f64().map(|x| x as f32).filter(|x| x.is_finite());
    let t = v["target"].as_array().filter(|a| a.len() == 3)?;
    let g = |i: usize| t[i].as_f64().map(|x| x as f32).filter(|x| x.is_finite());
    let cam = OrbitCamera {
        target: Vec3::new(g(0)?, g(1)?, g(2)?),
        distance: f("distance")?,
        yaw: f("yaw")?,
        pitch: f("pitch")?,
        fov_y: f("fov_y")?,
        front: f("front")?,
    };
    (cam.distance > 0.0 && cam.fov_y > 0.0).then_some(cam)
}

/// The stage, stepped to the shot's time and drawn from the item's
/// camera, and that camera.
pub(crate) fn picture(
    stage: &mut Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    frame: &Frame,
) -> (Rgba, OrbitCamera) {
    headless::ready(stage, lib, shot);
    let cam = match *frame {
        Frame::Subject => shot.camera(stage),
        Frame::Box(lo, hi) => {
            let corners: Vec<Vec3> = (0..8)
                .map(|i| Vec3::select(glam::BVec3::new(i & 1 != 0, i & 2 != 0, i & 4 != 0), hi, lo))
                .collect();
            shot.camera_on(stage.front, &corners)
        }
        Frame::Camera(c) => c,
    };
    (headless::picture(stage, viewport, lib, shot, &cam), cam)
}

/// One picture's record.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub item: Item,
    /// The image, relative to the gallery folder.
    pub image: Option<String>,
    /// What went into it.
    pub hash: String,
    /// What the model holds.
    pub info: Value,
    /// Where the picture was taken from.
    pub camera: Option<OrbitCamera>,
    pub error: Option<String>,
    /// Rendered this run (not kept from the last).
    pub rendered: bool,
}

/// 64-bit FNV-1a, for input hashes that stay the same across builds.
#[derive(Debug, Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn add(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
        // A separator, so ["ab", "c"] and ["a", "bc"] differ.
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3) ^ 0xff;
    }
}

/// Raised when the same inputs give other pictures, so galleries render
/// again: 3, pictures framed as close as shows the model from their angle,
/// by its vertices where they are drawn.
const PICTURES: &str = "3";

/// The picture depends on the renderer (`drawn`), shot, animation and
/// subject. For a model, include its supermodels and the textures its
/// meshes name. For a file, check beside it first. For a creature, include
/// each part's model, attachment, scale, colors and texture swaps.
pub fn input_hash(
    lib: &Library,
    item: &Item,
    shot: &Shot,
    animation: Option<&str>,
    drawn: &Drawn,
) -> String {
    let mut h = Fnv::new();
    h.add(drawn.0.as_bytes());
    h.add(PICTURES.as_bytes());
    h.add(format!("{shot:?}").as_bytes());
    if let Some(name) = animation {
        h.add(name.as_bytes());
    }
    h.add(format!("{:?}", item.what).as_bytes());
    h.add(format!("{:?}", item.frame).as_bytes());
    let mut beside = None;
    let mut models = Vec::new();
    let mut textures = Vec::new();
    match &item.what {
        What::Model(n) => models.push(n.clone()),
        What::File(p) => match std::fs::read(p) {
            Ok(d) => {
                h.add(&d);
                beside = p.parent().map(files_in);
                if let Ok(m) = mg_mdl::Model::read(&d) {
                    named(&m, &mut models, &mut textures);
                }
            }
            Err(e) => h.add(e.to_string().as_bytes()),
        },
        What::Creature(look) => {
            let p = subject::creature_preview(lib, look);
            parts(&mut h, p, &mut models, &mut textures);
        }
        What::Blueprint(input) => {
            let path = Path::new(input);
            let name = path.file_name().map_or(input.clone(), |n| n.to_string_lossy().into());
            let key = ResKey::from_filename(&name);
            let data = if path.is_file() {
                beside = path.parent().map(files_in);
                std::fs::read(path).ok()
            } else {
                key.and_then(|k| Some(lib.get(&k)?.into_owned()))
            };
            match (key, data) {
                (Some(k), Some(d)) => {
                    h.add(&d);
                    let p = subject::blueprint_preview(lib, k.restype, &name, &d);
                    parts(&mut h, p, &mut models, &mut textures);
                }
                _ => h.add(b"not found"),
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    while let Some(name) = models.pop() {
        if !seen.insert(name.to_ascii_lowercase()) || seen.len() > 256 {
            continue;
        }
        h.add(name.as_bytes());
        let Some(data) = resource(lib, beside.as_ref(), &name, ResType::MDL) else { continue };
        h.add(&data);
        if let Ok(m) = mg_mdl::Model::read(&data) {
            named(&m, &mut models, &mut textures);
        }
    }
    textures.sort();
    textures.dedup();
    for t in &textures {
        h.add(t.as_bytes());
        for ty in [ResType::MTR, ResType::DDS, ResType::TGA, ResType::PLT, ResType::TXI] {
            if let Some(d) = resource(lib, beside.as_ref(), t, ty) {
                h.add(&d);
            }
        }
    }
    format!("{:016x}", h.0)
}

/// A preview's parts: as composed, and each part's model and textures.
fn parts(
    h: &mut Fnv,
    preview: Result<mg_preview::Preview, mgv_stage::StageError>,
    models: &mut Vec<String>,
    textures: &mut Vec<String>,
) {
    match preview {
        Ok(p) => {
            h.add(format!("{p:?}").as_bytes());
            for part in std::iter::once(&p.base).chain(&p.parts) {
                models.push(part.model.clone());
                textures.extend(part.textures.values().cloned());
                textures.extend(part.env_map.clone());
            }
        }
        Err(e) => h.add(e.to_string().as_bytes()),
    }
}

/// A model's supermodel and the textures its meshes name.
fn named(m: &mg_mdl::Model, models: &mut Vec<String>, textures: &mut Vec<String>) {
    models.extend(m.supermodel.clone());
    for n in &m.nodes {
        if let NodeKind::Mesh(mesh) = &n.kind {
            textures.extend(mesh.textures.iter().flatten().map(|t| t.to_ascii_lowercase()));
        }
    }
}

/// A folder's files by lower-case name.
fn files_in(dir: &Path) -> BTreeMap<String, PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|e| (e.file_name().to_string_lossy().to_ascii_lowercase(), e.path())).collect()
}

/// A resource's bytes: a file of that name beside the opened file first,
/// as the library finds it once the file is opened, else the library's.
fn resource(
    lib: &Library,
    beside: Option<&BTreeMap<String, PathBuf>>,
    name: &str,
    ty: ResType,
) -> Option<Vec<u8>> {
    let file = beside.and_then(|files| {
        let name = format!("{}.{}", name.to_ascii_lowercase(), ty.extension()?);
        std::fs::read(files.get(&name)?).ok()
    });
    file.or_else(|| Some(lib.get(&ResKey::parse(name, ty)?)?.into_owned()))
}

/// What a model holds, for the manifest.
fn info(stage: &Stage) -> Value {
    let Some(a) = stage.actors().first() else { return Value::Null };
    let m = &a.model.model;
    let (mut faces, mut vertices) = (0, 0);
    for n in &m.nodes {
        if let Some(mesh) = n.mesh() {
            faces += mesh.faces.len();
            vertices += mesh.vertices.len();
        }
    }
    let bounds =
        stage.bounds().map(|(min, max)| json!({ "min": min.to_array(), "max": max.to_array() }));
    json!({
        "model": m.name,
        "classification": format!("{:?}", m.classification).to_lowercase(),
        "supermodel": m.supermodel,
        "nodes": m.nodes.len(),
        "faces": faces,
        "vertices": vertices,
        "parts": stage.actors().len() - 1,
        "animations": a.animations.names().collect::<Vec<_>>(),
        "playing": a.current().map(|(n, _)| n),
        "bounds": bounds,
    })
}

/// The last run's entries by id, from its manifest: their keys, facts and
/// cameras (an entry without one is drawn again).
fn previous(out: &Path) -> BTreeMap<String, (String, Value, OrbitCamera)> {
    let Ok(text) = std::fs::read_to_string(out.join("manifest.json")) else {
        return BTreeMap::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return BTreeMap::new() };
    v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["error"].is_null())
        .filter_map(|e| {
            Some((
                e["id"].as_str()?.to_string(),
                (e["hash"].as_str()?.to_string(), e["info"].clone(), camera_of(&e["camera"])?),
            ))
        })
        .collect()
}

/// Renders the items into `opts.out` (`images/ID.png`), then writes the
/// manifest and index. `progress` hears each item as it starts.
pub fn run(
    lib: &mut Library,
    gpu: &Gpu,
    items: &[Item],
    opts: &Options,
    progress: &mut dyn FnMut(usize, usize, &Item),
) -> Result<Run, GalleryError> {
    let images = opts.out.join("images");
    std::fs::create_dir_all(&images).map_err(|e| io(&images, e))?;
    let before = if opts.incremental { previous(&opts.out) } else { BTreeMap::new() };
    let drawn = Drawn::of(lib, gpu);
    let animation = opts.animation.as_deref();
    let mut stage = Stage::new(gpu.clone());
    let mut viewport = Viewport::new(gpu);
    let mut entries = Vec::with_capacity(items.len());
    let mut stale = Vec::new();
    for (i, item) in items.iter().enumerate() {
        progress(i, items.len(), item);
        let hash = input_hash(lib, item, &opts.shot, animation, &drawn);
        let file = format!("images/{}.png", item.id);
        let path = opts.out.join(&file);
        if let Some((_, info, camera)) = before.get(&item.id).filter(|(h, ..)| *h == hash)
            && path.is_file()
        {
            let kept = Entry {
                item: item.clone(),
                image: Some(file.clone()),
                hash: hash.clone(),
                info: info.clone(),
                camera: Some(*camera),
                error: None,
                rendered: false,
            };
            if !opts.verify {
                entries.push(kept);
                continue;
            }
            // Drawn again: the same bytes, or the key missed an input (the
            // new picture replaces the old below).
            if let Ok(()) = show(&mut stage, lib, item, animation) {
                let (img, _) = picture(&mut stage, &mut viewport, lib, &opts.shot, &item.frame);
                if std::fs::read(&path).is_ok_and(|old| old == render::png_bytes(&img)) {
                    entries.push(kept);
                    continue;
                }
            }
            stale.push(item.id.clone());
        }
        let shown = show(&mut stage, lib, item, animation);
        let entry = match shown {
            Ok(_) => {
                let (img, cam) = picture(&mut stage, &mut viewport, lib, &opts.shot, &item.frame);
                let path = opts.out.join(&file);
                mgv_stage::render::save_png(&img, &path).map_err(|e| io(&path, e))?;
                Entry {
                    item: item.clone(),
                    image: Some(file),
                    hash,
                    info: info(&stage),
                    camera: Some(cam),
                    error: None,
                    rendered: true,
                }
            }
            Err(e) => Entry {
                item: item.clone(),
                image: None,
                hash,
                info: Value::Null,
                camera: None,
                error: Some(e),
                rendered: true,
            },
        };
        entries.push(entry);
    }
    write_index(&opts.out, &opts.title, &opts.shot, &entries)?;
    Ok(Run { entries, shader_failures: viewport.shader_failures().to_vec(), stale })
}

/// A gallery's pictures, and the game's shaders that could not be drawn
/// in them (drawn with Moonglow's own instead): `vs/fs` pairs or programs,
/// and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub entries: Vec<Entry>,
    pub shader_failures: Vec<(String, String)>,
    /// With [`Options::verify`]: the items whose kept picture differed
    /// from the one drawn again (or which no longer drew), by id.
    pub stale: Vec<String>,
}

/// Puts an item on the stage, alone.
pub(crate) fn show(
    stage: &mut Stage,
    lib: &mut Library,
    item: &Item,
    animation: Option<&str>,
) -> Result<(), String> {
    let shown = match &item.what {
        What::Model(name) => ResKey::parse(name, ResType::MDL)
            .ok_or_else(|| format!("{name}: not a resource name"))
            .and_then(|k| lib.open_resource(k).map_err(|e| e.to_string()))
            .and_then(|o| subject::show(stage, lib, &o).map_err(|e| e.to_string())),
        What::File(p) => lib
            .open_file(p)
            .map_err(|e| e.to_string())
            .and_then(|o| subject::show(stage, lib, &o).map_err(|e| e.to_string())),
        What::Creature(look) => subject::show_creature(stage, lib, look).map_err(|e| e.to_string()),
        What::Blueprint(input) => lib
            .open_input(input)
            .map_err(|e| e.to_string())
            .and_then(|o| subject::show(stage, lib, &o).map_err(|e| e.to_string())),
    }?;
    shown.play_animation(stage, animation)
}

/// The manifest (`manifest.json`) and the page (`index.html`).
pub fn write_index(
    out: &Path,
    title: &str,
    shot: &Shot,
    entries: &[Entry],
) -> Result<(), GalleryError> {
    let items: Vec<Value> = entries
        .iter()
        .map(|e| {
            json!({
                "id": e.item.id,
                "label": e.item.label,
                "group": e.item.group,
                "input": e.item.what.input(),
                "box": match e.item.frame {
                    Frame::Box(lo, hi) => json!([lo.to_array(), hi.to_array()]),
                    _ => Value::Null,
                },
                "image": e.image,
                "hash": e.hash,
                "camera": e.camera.as_ref().map(camera_json),
                "info": e.info,
                "error": e.error,
            })
        })
        .collect();
    let manifest = json!({
        "title": title,
        "generator": format!("Moonglow Viewer {}", env!("CARGO_PKG_VERSION")),
        "shot": {
            "size": [shot.size.0, shot.size.1],
            "time": shot.time,
            "fps": shot.fps,
            "view": format!("{:?}", shot.view),
            "yaw": shot.yaw,
            "pitch": shot.pitch,
            "zoom": shot.zoom,
            "plt_colors": shot.plt_colors,
            "sky": shot.sky,
            "backdrop": shot.backdrop.as_ref().map(|b| json!({
                "name": b.name,
                "fit": format!("{:?}", b.fit).to_lowercase(),
            })),
        },
        "items": items,
    });
    let text = serde_json::to_string_pretty(&manifest).expect("JSON values serialise") + "\n";
    let path = out.join("manifest.json");
    std::fs::write(&path, text).map_err(|e| io(&path, e))?;
    let path = out.join("index.html");
    std::fs::write(&path, index_html(title, entries)).map_err(|e| io(&path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        assert!(matches("plc_*", "plc_a01"));
        assert!(matches("PLC_A0?", "plc_a01"));
        assert!(!matches("plc_a0?", "plc_a011"));
        assert!(matches("*golem*", "c_golemerald"));
        assert!(matches("*", ""));
        assert!(!matches("c_*", "plc_a01"));
    }

    #[test]
    fn sources() {
        assert_eq!(Source::parse("2da:placeables").unwrap(), Source::Table(Table::Placeables));
        assert_eq!(Source::parse("appearance.2da").unwrap(), Source::Table(Table::Appearance));
        assert_eq!(Source::parse("plc_*").unwrap(), Source::Pattern("plc_*".into()));
        assert!(Source::parse("2da:nothing").is_err());
        assert!(matches!(Source::parse("folder:/x").unwrap(), Source::Folder(_)));
    }

    fn model(name: &str, sup: &str, bitmap: &str) -> String {
        format!(
            "newmodel {name}\nsetsupermodel {name} {sup}\nclassification character\n\
             beginmodelgeom {name}\nnode dummy {name}\n  parent NULL\nendnode\n\
             node trimesh plane\n  parent {name}\n  bitmap {bitmap}\n  verts 3\n    0 0 0\n\
             1 0 0\n    0 1 0\n  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
             endmodelgeom {name}\ndonemodel {name}\n"
        )
    }

    /// A file's key follows the supermodel and the textures beside it, and
    /// only them; a model's, the same through the library.
    #[test]
    fn a_file_s_key_follows_what_it_draws() {
        let dir = std::env::temp_dir().join(format!("mgv-gallery-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |f: &str, s: &str| std::fs::write(dir.join(f), s).unwrap();
        write("a.mdl", &model("a", "sup1", "tex1"));
        write("sup1.mdl", &model("sup1", "NULL", "tex2"));
        write("TEX1.tga", "one");
        write("tex2.tga", "two");
        write("other.tga", "three");
        let mut lib = Library::open(None).unwrap();
        let shot = Shot::default();
        let drawn = Drawn::new("test");
        let file = Item {
            id: "a".into(),
            label: "a".into(),
            group: None,
            what: What::File(dir.join("a.mdl")),
            frame: Frame::Subject,
        };
        let key = |lib: &Library, item: &Item| input_hash(lib, item, &shot, None, &drawn);
        let first = key(&lib, &file);
        assert_eq!(key(&lib, &file), first, "the same inputs, the same key");
        write("other.tga", "changed");
        assert_eq!(key(&lib, &file), first, "a texture it doesn't name");
        write("TEX1.tga", "changed");
        let second = key(&lib, &file);
        assert_ne!(second, first, "its own texture (a name in any case)");
        write("tex2.tga", "changed");
        let third = key(&lib, &file);
        assert_ne!(third, second, "its supermodel's texture");
        write("sup1.mdl", &model("sup1", "NULL", "tex3"));
        assert_ne!(key(&lib, &file), third, "its supermodel");
        // A model by name: the same, through the library's layers.
        write("tex3.tga", "new");
        lib.add_folder(&dir);
        let named = Item {
            id: "a".into(),
            label: "a".into(),
            group: None,
            what: What::Model("a".into()),
            frame: Frame::Subject,
        };
        let before = key(&lib, &named);
        write("tex3.tga", "changed");
        lib.changed();
        assert_ne!(key(&lib, &named), before, "a model's supermodel's texture");
        assert_ne!(
            input_hash(&lib, &named, &shot, None, &Drawn::new("another driver")),
            key(&lib, &named),
            "what draws it"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn list(text: &str) -> Result<Vec<Item>, GalleryError> {
        let dir = std::env::temp_dir().join(format!("mgv-gallery-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{:x}.txt", Fnv::new().0 ^ text.len() as u64));
        std::fs::write(&path, text).unwrap();
        let items = list_items(&path);
        let _ = std::fs::remove_file(&path);
        items
    }

    /// A list's lines: inputs, boxes, ids made safe and unique; bad lines
    /// named, never a panic.
    #[test]
    fn lists_are_read_line_by_line() {
        let items = list(
            "# a sweep\n\nplc_a01\nnw_chicken.UTC -1 -1 0 1 1 2\nappearance:6\n\
             dir/with space/plc_a01.mdl\nPLC_A01  0 0 0  1 1 1\n",
        )
        .unwrap();
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "plc_a01",
                "nw_chicken_utc",
                "appearance_6",
                "dir_with_space_plc_a01_mdl",
                "plc_a01_2"
            ]
        );
        assert_eq!(items[0].what, What::Model("plc_a01".into()));
        assert_eq!(items[0].frame, Frame::Subject);
        assert_eq!(items[1].what, What::Blueprint("nw_chicken.utc".into()));
        assert_eq!(
            items[1].frame,
            Frame::Box(Vec3::new(-1.0, -1.0, 0.0), Vec3::new(1.0, 1.0, 2.0))
        );
        assert_eq!(items[2].what, What::Creature(CreatureLook::new(6)));
        assert_eq!(items[3].what, What::Model("dir/with space/plc_a01".into()));
        assert_eq!(items[4].frame, Frame::Box(Vec3::ZERO, Vec3::ONE));
        for bad in [
            "plc_a01 1 2 3 4 5\n",
            "plc_a01 0 0 0 1 1 NaN\n",
            "plc_a01 1 0 0 0 1 1\n",
            "0 0 0 1 1 1\n",
            "appearance:six\n",
            "plc_a01.tga\n",
        ] {
            let e = list(bad).unwrap_err().to_string();
            assert!(e.contains(":1: "), "{bad:?}: {e}");
        }
    }

    /// A camera goes into the manifest and comes back the same; a broken
    /// one is none.
    #[test]
    fn cameras_round_trip_through_the_manifest() {
        let cam = OrbitCamera {
            target: Vec3::new(0.1, -2.5, 1.0 / 3.0),
            distance: 7.25,
            ..Default::default()
        };
        let text = serde_json::to_string(&camera_json(&cam)).unwrap();
        assert_eq!(camera_of(&serde_json::from_str(&text).unwrap()), Some(cam));
        assert_eq!(camera_of(&json!({ "target": [0, 0], "distance": 1 })), None);
        assert_eq!(camera_of(&Value::Null), None);
    }

    /// Both the animation and the frame are part of the key.
    #[test]
    fn the_animation_and_frame_are_in_the_key() {
        let lib = Library::open(None).unwrap();
        let (shot, drawn) = (Shot::default(), Drawn::new("test"));
        let mut item = Item {
            id: "x".into(),
            label: "x".into(),
            group: None,
            what: What::Model("x".into()),
            frame: Frame::Subject,
        };
        let subject = input_hash(&lib, &item, &shot, None, &drawn);
        let closed = input_hash(&lib, &item, &shot, Some("closed"), &drawn);
        assert_ne!(subject, closed);
        assert_ne!(closed, input_hash(&lib, &item, &shot, Some("opened1"), &drawn));
        item.frame = Frame::Box(Vec3::ZERO, Vec3::ONE);
        let boxed = input_hash(&lib, &item, &shot, None, &drawn);
        item.frame = Frame::Box(Vec3::ZERO, Vec3::splat(2.0));
        assert!(subject != boxed && boxed != input_hash(&lib, &item, &shot, None, &drawn));
    }

    #[test]
    fn hashes_are_stable() {
        let mut h = Fnv::new();
        h.add(b"plc_a01");
        assert_eq!(h.0, {
            let mut g = Fnv::new();
            g.add(b"plc_a01");
            g.0
        });
        let mut a = Fnv::new();
        a.add(b"ab");
        a.add(b"c");
        let mut b = Fnv::new();
        b.add(b"a");
        b.add(b"bc");
        assert_ne!(a.0, b.0);
    }
}
