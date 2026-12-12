//! The graphs of the base game's modules, against the counts the module
//! map's proposal measured with its prototype (docs/module-map-proposal.md
//! §1.1 and §1.3). The scripted counts are the prototype's, which read
//! the module's own scripts; the game's are left out (`Source::script`).

use mg_resman::GameInstall;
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
