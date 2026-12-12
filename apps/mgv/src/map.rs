//! `mgv map`: a module's areas and links, the layout of its exteriors, a
//! picture of each linked area, the stitched PNG of the sheet and the web
//! bundle that shows them (docs/module-map-proposal.md).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Args;
use mgv_map::bundle;
use mgv_map::layout::{DEFAULT_SCALE, Layout, LayoutFile, Role};
use mgv_map::sheet::Sheet;
use mgv_stage::Viewport;
use mgv_stage::area::{AreaShot, area_picture};
use mgv_stage::headless::Shot;

use crate::{Cli, area_files, module_game, shader_warnings};

/// Exposure of the interiors' pages, stops (MM-9).
const PAGE_EXPOSURE: f32 = 1.5;

/// What `mgv map` does beyond reading the module.
#[derive(Args, Debug)]
pub(crate) struct MapArgs {
    /// Pixels a tile of the areas on the sheet (default: the layout
    /// file's, else 64); a page is drawn up to a half larger. The
    /// stitched PNG is at half of it, lowered where a side would pass
    /// 16,384 pixels.
    #[arg(long, value_name = "PIXELS")]
    scale: Option<u32>,
    /// The layout file (default: map.toml beside the module, or in a
    /// module folder), which places areas, puts them on the sheet or on
    /// a page or leaves them out, and adds links.
    #[arg(long, value_name = "FILE")]
    layout: Option<PathBuf>,
    /// Write the layout (the automatic one, with the file's changes) as
    /// map.toml in the output folder, for the builder to edit.
    #[arg(long)]
    write_layout: bool,
    /// Leave the placed creatures, doors, placeables and items out of the
    /// pictures.
    #[arg(long)]
    no_objects: bool,
    /// The areas at night (default: by day).
    #[arg(long)]
    night: bool,
    /// The stitched PNG without the areas' names and the lines between
    /// exteriors.
    #[arg(long)]
    plain: bool,
    /// Write sheet.png and graph.json only, and no web bundle (the areas
    /// are still drawn, to make the sheet).
    #[arg(long, conflicts_with = "graph_only")]
    png_only: bool,
    /// Write graph.json and stop (no graphics card needed).
    #[arg(long)]
    graph_only: bool,
    /// Print what was written, the counts and the sheet as JSON.
    #[arg(long)]
    json: bool,
}

impl MapArgs {
    /// Whether the run opens no graphics card device (`--graph-only`).
    pub(crate) fn without_device(&self) -> bool {
        self.graph_only
    }
}

/// The layout file to read: the one asked for, else `map.toml` beside the
/// module (inside a module folder).
fn layout_path(module: &Path, asked: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = asked {
        return Some(p.to_path_buf());
    }
    let dir = if module.is_dir() {
        module.to_path_buf()
    } else {
        match module.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        }
    };
    Some(dir.join("map.toml")).filter(|p| p.is_file())
}

/// The picture of an area as the map wants it: a page (an interior) with
/// the faded parts left out and brighter, an area of the sheet with its
/// roofs (MM-9).
fn shot(a: &MapArgs, role: Role, px: u32) -> AreaShot {
    let page = role == Role::Page;
    AreaShot {
        shot: Shot { game_shaders: true, ..Shot::default() },
        objects: !a.no_objects,
        fade: page,
        night: Some(a.night),
        fog: false,
        even_light: false,
        exposure: if page { PAGE_EXPOSURE } else { 0.0 },
        map_scale: Some(px),
    }
}

pub(crate) fn run(cli: &Cli, module: &Path, output: &Path, a: &MapArgs) -> Result<()> {
    let game = module_game(cli, module)?;
    let mut graph =
        mgv_map::Graph::read(&game).map_err(|e| anyhow!("{}: {e}", module.display()))?;
    for (area, why) in &graph.unread {
        eprintln!("mgv: warning: {area}: not read ({why})");
    }
    let source = layout_path(module, a.layout.as_deref());
    let file = match &source {
        Some(p) => {
            let text = std::fs::read_to_string(p).with_context(|| p.display().to_string())?;
            let file = LayoutFile::parse(&text).map_err(|e| anyhow!("{}: {e}", p.display()))?;
            file.apply(&mut graph).map_err(|e| anyhow!("{}: {e}", p.display()))?;
            file
        }
        None => LayoutFile::default(),
    };
    let layout = Layout::new(&graph, &file, a.scale);
    std::fs::create_dir_all(output).with_context(|| output.display().to_string())?;
    let mut written = Vec::new();
    if a.graph_only || a.png_only {
        write(&mut written, output, "graph.json", graph.to_json_with(&layout).as_bytes())?;
    }
    if a.write_layout {
        let into = output.join("map.toml");
        if let Some(from) = source.as_ref().filter(|p| same_file(p, &into)) {
            bail!("--write-layout would overwrite {}: write into another folder", from.display());
        }
        write(&mut written, output, "map.toml", layout.to_toml(&graph).as_bytes())?;
    }

    let mut rendered = 0;
    let mut failed = Vec::new();
    let mut web = (!a.png_only && !a.graph_only).then(|| bundle::Bundle::new(output));
    if !a.graph_only {
        if layout.sheet_lowered {
            let side = u64::from(layout.width.max(layout.height));
            let first = (layout.scale / 2).max(1);
            let max = mgv_map::layout::MAX_SHEET_SIDE;
            eprintln!(
                "mgv: the sheet is {} by {} tiles: at {first} pixels a tile its longer side would \
                 be {} pixels, past {max}; drawn at {} pixels a tile{}",
                layout.width,
                layout.height,
                side * u64::from(first),
                layout.sheet_scale,
                if side > u64::from(max) { ", still past it (the least scale)" } else { "" },
            );
        }
        let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
        let mut vp = Viewport::new(&gpu);
        let mut sheet = Sheet::new(&layout);
        for place in layout.areas.iter().filter(|p| matches!(p.role, Role::Sheet | Role::Page)) {
            let name = &place.resref;
            let px = place.scale.unwrap_or(DEFAULT_SCALE);
            let drawn = area_files(&game, name).and_then(|(are, git)| {
                area_picture(&gpu, &mut vp, &game, &are, &git, &shot(a, place.role, px))
                    .map_err(|e| anyhow!("{name}: {e}"))
            });
            let drawn = match drawn {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("mgv: warning: {e}");
                    failed.push(name.clone());
                    continue;
                }
            };
            if drawn.failed_tiles > 0 {
                eprintln!(
                    "mgv: {name}: {} of {} tiles drawn as nothing (their models did not load)",
                    drawn.failed_tiles, drawn.tiles
                );
            }
            if let Some(b) = web.as_mut() {
                b.add(name, px, &drawn.picture)
                    .with_context(|| format!("{name}: {}", output.display()))?;
            }
            if let Some(s) = sheet.as_mut() {
                s.put(&layout, &graph, name, &drawn.picture);
            }
            rendered += 1;
        }
        shader_warnings(vp.shader_failures());
        if let Some(mut s) = sheet {
            if !a.plain {
                s.annotate(&layout, &graph);
            }
            let path = output.join("sheet.png");
            mgv_stage::render::save_png(&s.into_image(), &path)
                .with_context(|| path.display().to_string())?;
            written.push(path);
        }
    }
    let files = web.as_ref().map_or(0, |b| b.files);
    if let Some(b) = web {
        written.extend(b.finish(&graph, &layout).with_context(|| output.display().to_string())?);
    }

    if a.json {
        let (fits, lines) = layout.fitting();
        let count = |r: Role| layout.areas.iter().filter(|p| p.role == r).count();
        let (w, h) = layout.sheet_pixels();
        let out = serde_json::json!({
            "written": written,
            "counts": graph.counts,
            "lines": { "fit": fits, "total": lines },
            "sheet": {
                "tiles": [layout.width, layout.height],
                "pixels": [w, h],
                "scale": layout.sheet_scale,
                "lowered": layout.sheet_lowered,
            },
            "areas": {
                "sheet": count(Role::Sheet),
                "page": count(Role::Page),
                "skipped": count(Role::Skipped),
                "unlinked": count(Role::Unlinked),
            },
            "rendered": rendered,
            "picture_files": files,
            "failed": failed,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for p in &written {
            if !p.starts_with(output.join("a")) {
                eprintln!("{}", p.display());
            }
        }
    }
    if !failed.is_empty() {
        bail!("{} areas were not drawn: {}", failed.len(), failed.join(", "));
    }
    Ok(())
}

/// Writes `name` into `dir` and lists it in `written`.
fn write(written: &mut Vec<PathBuf>, dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let p = dir.join(name);
    std::fs::write(&p, bytes).with_context(|| p.display().to_string())?;
    written.push(p);
    Ok(())
}

/// Whether two paths are one file (or would be, for one not yet there).
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::Cmd;

    fn module(root: &Path) -> Option<PathBuf> {
        let module = root.join("data/nwm/Chapter2.nwm");
        if !module.is_file() {
            eprintln!("skipped: no {}", module.display());
            return None;
        }
        Some(module)
    }

    /// A map picture's pixel is a place of the area: the doors of an area
    /// are drawn with `objects` at the pixel (X / 10 * px, (H - Y / 10) *
    /// px) the map computes, and the picture is the same without them
    /// where there is no object.
    #[test]
    fn a_door_is_drawn_at_its_computed_pixel() {
        let root = mg_testkit::corpus!();
        let Some(module) = module(&root) else { return };
        mg_testkit::gpu::hold();
        let Some(gpu) = mg_render::Gpu::headless() else { return };
        let args = ["mgv", "--root", root.to_str().unwrap(), "--no-user-dir", "area", "x", "x"];
        let cli = Cli::try_parse_from(args).unwrap();
        let game = module_game(&cli, &module).unwrap();
        let graph = mgv_map::Graph::read(&game).unwrap();
        // A small area with a door well away from its middle row.
        let door_of = |a: &mgv_map::Area| {
            graph.links.iter().find(|l| {
                let off = (a.height as f32 * 10.0 - 2.0 * l.y).abs();
                l.area == a.resref
                    && l.kind == "door"
                    && l.grade == mgv_map::Grade::Static
                    && off > 20.0
            })
        };
        let small = |a: &&mgv_map::Area| (8..=16).contains(&a.height) && a.width <= 16;
        let area = graph.areas.iter().filter(small).find(|a| door_of(a).is_some()).unwrap();
        let (area, height) = (area.resref.as_str(), area.height);
        let px = 16u32;
        let (are, git) = area_files(&game, area).unwrap();
        let mut vp = Viewport::new(&gpu);
        let mut draw = |objects: bool| {
            let a = AreaShot { objects, map_scale: Some(px), ..AreaShot::default() };
            area_picture(&gpu, &mut vp, &game, &are, &git, &a).unwrap().picture
        };
        let (without, with) = (draw(false), draw(true));
        assert_eq!(without.width, graph.area(area).unwrap().width * px);
        assert_eq!(without.height, height * px);
        let window = |x: f32, y: f32| {
            let (cx, cy) =
                ((x / 10.0 * px as f32) as i64, ((height as f32 - y / 10.0) * px as f32) as i64);
            let mut differ = 0;
            for py in cy - 3..cy + 3 {
                for pxl in cx - 3..cx + 3 {
                    let ok = pxl >= 0
                        && py >= 0
                        && pxl < without.width as i64
                        && py < without.height as i64;
                    if ok
                        && without.pixel(pxl as u32, py as u32) != with.pixel(pxl as u32, py as u32)
                    {
                        differ += 1;
                    }
                }
            }
            differ
        };
        // (Some doors are drawn as nothing: the invisible ones.)
        let drawn: Vec<_> = graph
            .links
            .iter()
            .filter(|l| l.area == area && l.kind == "door" && window(l.x, l.y) > 0)
            .collect();
        assert!(!drawn.is_empty(), "a door of {area} is drawn at its pixel");
        // North is up: the door is not where its mirror image in y is.
        // The drawn door farthest from the middle row: its mirror image in y
        // lies in another part of the picture.
        let far = |l: &&&mgv_map::Link| ((height as f32 * 10.0 - 2.0 * l.y).abs() * 100.0) as i64;
        let d = drawn.iter().max_by_key(far).unwrap();
        let mirrored = window(d.x, height as f32 * 10.0 - d.y);
        assert!(window(d.x, d.y) > 4 * mirrored, "{}: north is up", d.tag);
    }

    /// Every file under `dir`, by path relative to it, with its bytes.
    fn files(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, at: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(at).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    let name = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                    out.insert(name, std::fs::read(&p).unwrap());
                }
            }
        }
        let mut out = Default::default();
        walk(dir, dir, &mut out);
        out
    }

    /// `mgv map` on a shipped module writes the web bundle (the page, the
    /// data, the sheet and each linked area's levels), the same bytes
    /// twice; `--png-only` writes the sheet and graph.json alone.
    #[test]
    fn map_writes_the_bundle_the_sheet_and_the_graph() {
        let root = mg_testkit::corpus!();
        let Some(module) = module(&root) else { return };
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            return;
        }
        let out = mg_testkit::scratch_dir("mgv_map_sheet");
        let run = |name: &str, extra: &[&str]| {
            let dir = out.join(name);
            let (r, m, o) =
                (root.to_str().unwrap(), module.to_str().unwrap(), dir.to_str().unwrap());
            let mut args = vec!["mgv", "--root", r, "--no-user-dir", "map", m, "-o", o];
            args.extend(["--scale", "8"]);
            args.extend(extra);
            let cli = Cli::try_parse_from(args).unwrap();
            assert!(matches!(cli.cmd, Cmd::Map { .. }));
            crate::run(cli).unwrap();
            dir
        };
        let a = run("one", &["--write-layout"]);
        let b = run("two", &["--write-layout"]);
        let (fa, fb) = (files(&a), files(&b));
        assert_eq!(fa.keys().collect::<Vec<_>>(), fb.keys().collect::<Vec<_>>());
        for (name, bytes) in &fa {
            assert!(bytes == &fb[name], "{name}: the same bytes twice");
        }
        for f in [
            "index.html",
            "viewer.js",
            "viewer.css",
            "openseadragon.min.js",
            "openseadragon-LICENSE.txt",
            "graph.js",
            "graph.json",
            "sheet.png",
            "map.toml",
            "a/a11_town_farm.jpg",
        ] {
            assert!(fa.contains_key(f), "{f}");
        }
        let graph: serde_json::Value = serde_json::from_slice(&fa["graph.json"]).unwrap();
        assert_eq!(graph["layout"]["width"], 127);
        let pictures = graph["pictures"].as_object().unwrap();
        assert_eq!(pictures.len(), 77, "every linked area has a picture");
        let levels: usize = pictures.values().map(|p| p["levels"].as_array().unwrap().len()).sum();
        let in_a = fa.keys().filter(|k| k.starts_with("a/")).count();
        assert_eq!(in_a, levels, "a file for each level, and no other");
        assert!(
            !fa.keys().any(|k| k.starts_with("a/") && !levels_name(k)),
            "the files are named a/RESREF.EXT or a/RESREF.N.EXT"
        );
        let decoded =
            png::Decoder::new(std::io::Cursor::new(&fa["sheet.png"])).read_info().unwrap();
        assert_eq!(
            (decoded.info().width, decoded.info().height),
            (127 * 4, 75 * 4),
            "half the scale"
        );
        // The written layout, given back, changes nothing.
        let c = run("three", &["--layout", a.join("map.toml").to_str().unwrap(), "--plain"]);
        assert_eq!(fa["graph.json"], std::fs::read(c.join("graph.json")).unwrap());
        assert_ne!(
            fa["sheet.png"],
            std::fs::read(c.join("sheet.png")).unwrap(),
            "--plain leaves the lines out"
        );
        // --png-only: the sheet and graph.json, no page, no pictures.
        let d = files(&run("four", &["--png-only"]));
        assert_eq!(d.keys().collect::<Vec<_>>(), ["graph.json", "sheet.png"]);
        assert_eq!(d["sheet.png"], fa["sheet.png"]);
        let plain: serde_json::Value = serde_json::from_slice(&d["graph.json"]).unwrap();
        assert!(plain.get("pictures").is_none());
        std::fs::remove_dir_all(&out).unwrap();
    }

    /// `a/RESREF.EXT` or `a/RESREF.2.EXT`.
    fn levels_name(k: &str) -> bool {
        let rest = k.strip_prefix("a/").unwrap();
        let parts: Vec<_> = rest.split('.').collect();
        matches!(parts.len(), 2 | 3)
            && parts.last() == Some(&"jpg")
            && (parts.len() == 2 || matches!(parts[1], "2" | "4"))
    }
}
