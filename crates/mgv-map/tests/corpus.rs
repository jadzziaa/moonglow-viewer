//! The graphs of the base game's modules, against the counts the module
//! map's proposal measured with its prototype (docs/module-map-proposal.md
//! §1.1 and §1.3). The scripted counts are the prototype's, which read
//! the module's own scripts; the game's are left out (`Source::script`).

use mg_resman::GameInstall;
use mgv_map::layout::{Layout, LayoutFile};
use mgv_map::{Grade, Graph};

fn graph(root: &std::path::Path, module: &str) -> Option<Graph> {
    let path = root.join("data/nwm").join(module);
    if !path.is_file() {
        eprintln!("skipped: no {}", path.display());
        return None;
    }
    let install = GameInstall { user_dir: None, ..GameInstall::new(root, None, "en") };
    let m = mg_module::Module::open(&path).unwrap();
    let game = mg_rules::GameData::open(&install).unwrap();
    let game = m.game_data_over(game, &install).unwrap().game;
    Some(Graph::read(&game).unwrap())
}

#[test]
fn the_base_game_s_modules_link_as_measured() {
    let root = mg_testkit::corpus!();
    // (Module, areas, static doors and triggers, dangling, guessed, unknown.)
    for (module, areas, doors, triggers, dangling, guessed, unknown) in
        [("XP1-Chapter 1.nwm", 39, 79, 0, 0, 23, 1), ("Chapter2.nwm", 79, 160, 14, 3, 4, 2)]
    {
        let Some(g) = graph(&root, module) else { continue };
        let c = &g.counts;
        eprintln!("{module}: {c:?}");
        assert!(g.unread.is_empty(), "{module}: {:?}", g.unread);
        assert_eq!(c.areas, areas, "{module}: areas");
        let statics = c.static_doors + c.static_triggers;
        assert_eq!(statics + c.dangling, g.links.iter().filter(|l| l.script.is_none()).count());
        assert_eq!((c.static_doors, c.static_triggers), (doors, triggers), "{module}: static");
        assert_eq!(c.dangling, dangling, "{module}: dangling");
        assert_eq!(
            (c.guessed, c.unknown),
            (guessed, unknown),
            "{module}: scripted (the module's own scripts)"
        );
        for l in g.links.iter().filter(|l| l.grade == Grade::Static) {
            assert!(g.area(l.to_area.as_deref().unwrap()).is_some(), "{module}: {l:?}");
        }
        assert_eq!(g.to_json(), graph(&root, module).unwrap().to_json(), "{module}: same bytes");
    }
}

/// The layout of the base game's modules against what the prototype
/// measured (docs/module-map-proposal.md §3.3): the transitions between
/// exteriors that the layout keeps true, and the sheet's size at 32 pixels
/// a tile.
#[test]
fn the_base_game_s_modules_lay_out_as_the_prototype_did() {
    let root = mg_testkit::corpus!();
    // (Module, lines that fit, lines, sheet size in pixels.)
    for (module, fits, lines, size) in
        [("XP1-Chapter 1.nwm", 4, 10, (1472, 1472)), ("Chapter2.nwm", 16, 27, (4064, 2400))]
    {
        let Some(g) = graph(&root, module) else { continue };
        let l = Layout::new(&g, &LayoutFile::default(), None);
        eprintln!(
            "{module}: fits {:?}, sheet {:?}, {:?} tiles",
            l.fitting(),
            l.sheet_pixels(),
            (l.width, l.height)
        );
        assert_eq!(l.fitting(), (fits, lines), "{module}: transitions that fit");
        assert_eq!(l.sheet_pixels(), size, "{module}: sheet at 32 px a tile");
        assert!(!l.sheet_lowered);
        // No two areas of the sheet touch.
        let on: Vec<_> = l.areas.iter().filter(|p| p.at.is_some()).collect();
        for (i, p) in on.iter().enumerate() {
            let rect = |p: &mgv_map::layout::Place| {
                let a = g.area(&p.resref).unwrap();
                let [x, y] = p.at.unwrap();
                (x, y, x + a.width, y + a.height)
            };
            let (x0, y0, x1, y1) = rect(p);
            for q in &on[i + 1..] {
                let (u0, v0, u1, v1) = rect(q);
                assert!(x1 <= u0 || u1 <= x0 || y1 <= v0 || v1 <= y0, "{module}: {p:?} on {q:?}");
            }
        }
        let again = Layout::new(&g, &LayoutFile::default(), None);
        assert_eq!(again, l, "{module}: the same layout");
        assert_eq!(g.to_json_with(&l), g.to_json_with(&again), "{module}: same bytes");
    }
}

/// The bundle's data, read back from the files: the two ends of every
/// link are in areas the bundle has, and each end's point lies inside its
/// area's picture. (The pictures are blank here, of the size the command
/// draws: the writer is the real one, a graphics card is not needed.)
#[test]
fn the_bundle_s_data_has_both_ends_of_every_link_inside_its_pictures() {
    use mgv_map::bundle::Bundle;
    use mgv_map::layout::Role;
    use serde_json::Value;

    let root = mg_testkit::corpus!();
    for module in ["XP1-Chapter 1.nwm", "Chapter2.nwm"] {
        let Some(g) = graph(&root, module) else { continue };
        let scale = 8u32;
        let layout = Layout::new(&g, &LayoutFile::default(), Some(scale));
        let dir = mg_testkit::scratch_dir(&format!("mgv_map_bundle_{}", module.len()));
        let mut bundle = Bundle::new(&dir);
        let mut drawn = Vec::new();
        for p in layout.areas.iter().filter(|p| matches!(p.role, Role::Sheet | Role::Page)) {
            let a = g.area(&p.resref).unwrap();
            let px = p.scale.unwrap();
            assert!(
                (scale..=scale * 3 / 2).contains(&px),
                "{}: a page is drawn up to a half larger",
                p.resref
            );
            bundle.add(&p.resref, px, &mg_image::Rgba::new(a.width * px, a.height * px)).unwrap();
            drawn.push(p.resref.clone());
        }
        bundle.finish(&g, &layout).unwrap();

        let js = std::fs::read_to_string(dir.join("graph.js")).unwrap();
        let json = js.strip_prefix("window.MODULE_MAP = ").unwrap().strip_suffix(";\n").unwrap();
        let data: Value = serde_json::from_str(json).unwrap();
        let file: Value =
            serde_json::from_slice(&std::fs::read(dir.join("graph.json")).unwrap()).unwrap();
        assert_eq!(data, file, "{module}: graph.js and graph.json hold the same data");
        for f in ["index.html", "viewer.js", "viewer.css", "openseadragon.min.js"] {
            assert!(dir.join(f).is_file(), "{module}: {f}");
        }

        let areas: std::collections::BTreeMap<&str, &Value> = data["areas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a["resref"].as_str().unwrap(), a))
            .collect();
        let picture = |r: &str| data["pictures"].get(r);
        let inside = |area: &str, x: f64, y: f64| -> bool {
            let (a, pic) = (areas[area], picture(area).unwrap());
            let s = pic["scale"].as_f64().unwrap();
            let (w, h) = (a["width"].as_f64().unwrap(), a["height"].as_f64().unwrap());
            assert_eq!(pic["width"].as_f64().unwrap(), w * s);
            assert_eq!(pic["height"].as_f64().unwrap(), h * s);
            // A pixel of the picture: X / 10 * scale across, (H - Y / 10) * scale down.
            let (px, py) = (x / 10.0 * s, (h - y / 10.0) * s);
            (0.0..=w * s).contains(&px) && (0.0..=h * s).contains(&py)
        };
        let (mut markers, mut ends) = (0, 0);
        let mut outside = Vec::new();
        for (i, l) in data["links"].as_array().unwrap().iter().enumerate() {
            let area = l["area"].as_str().unwrap();
            assert!(areas.contains_key(area), "{module}: link {i}: area {area}");
            let to = l["to_area"].as_str();
            if let Some(to) = to {
                assert!(areas.contains_key(to), "{module}: link {i}: destination {to}");
            }
            if picture(area).is_none() {
                continue; // an area without a picture has no marker
            }
            markers += 1;
            let (x, y) = (l["x"].as_f64().unwrap(), l["y"].as_f64().unwrap());
            if !inside(area, x, y) {
                outside.push(format!("link {i} in {area} at ({x}, {y})"));
            }
            if let (Some(to), Some(tx), Some(ty)) = (to, l["to_x"].as_f64(), l["to_y"].as_f64())
                && picture(to).is_some()
            {
                ends += 1;
                if !inside(to, tx, ty) {
                    outside.push(format!("link {i} to {to} at ({tx}, {ty})"));
                }
            }
        }
        assert!(outside.is_empty(), "{module}: points outside their pictures: {outside:?}");
        assert!(markers > 50 && ends > 40, "{module}: {markers} markers, {ends} arrivals");

        // Each area with a marker has its level files on disk, at the
        // sizes the data says.
        let pictures = data["pictures"].as_object().unwrap();
        assert_eq!(pictures.len(), drawn.len(), "{module}: a picture for each drawn area");
        for r in &drawn {
            let levels = pictures[r]["levels"].as_array().unwrap();
            assert!(!levels.is_empty(), "{module}: {r} has levels");
            for l in levels {
                let file = l["file"].as_str().expect("these areas are small: not cut");
                assert!(dir.join(file).is_file(), "{module}: {file}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
