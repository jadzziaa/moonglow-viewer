//! Galleries of the game's models and creatures: their keys and
//! `--verify-cache`.

use mg_core::ResType;
use mg_resman::{GameInstall, ResKey};
use mgv_gallery::{Drawn, Item, Options, What, input_hash, run};
use mgv_library::Library;
use mgv_stage::headless::Shot;
use mgv_stage::subject::{self, CreatureLook};

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mgv-gallery-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn item(id: &str, what: What) -> Item {
    Item { id: id.into(), label: id.into(), group: None, what }
}

/// A creature's key follows its parts: a body part's model changed in a
/// folder over the game changes it. (No GPU: the key alone.)
#[test]
fn a_creature_s_key_follows_its_parts() {
    let root = mg_testkit::corpus!();
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let look = CreatureLook::new(6);
    let creature = item("human", What::Creature(look));
    let (shot, drawn) = (Shot::default(), Drawn::new("test"));
    let before = input_hash(&lib, &creature, &shot, &drawn);
    let preview = subject::creature_preview(&lib, &look).unwrap();
    let part = preview.parts.iter().find(|p| p.model != preview.base.model).expect("a part");
    let key = ResKey::parse(&part.model, ResType::MDL).unwrap();
    let mut bytes = lib.get(&key).expect("the part's model").into_owned();
    bytes.extend_from_slice(b"\n");
    let dir = scratch("creature");
    std::fs::write(dir.join(format!("{}.mdl", part.model)), bytes).unwrap();
    lib.add_folder(&dir);
    assert_ne!(input_hash(&lib, &creature, &shot, &drawn), before, "{} changed", part.model);
    let other = item("dwarf", What::Creature(CreatureLook::new(0)));
    assert_ne!(input_hash(&lib, &other, &shot, &drawn), before, "another row");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--verify-cache`: kept pictures drawn again are the same; one changed
/// on disk is named and drawn anew.
#[test]
fn verifying_the_cache_finds_a_changed_picture() {
    let root = mg_testkit::corpus!();
    mg_testkit::gpu::hold();
    let Some(gpu) = mg_render::Gpu::headless() else {
        eprintln!("skipped: no GPU adapter");
        return;
    };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let out = scratch("verify");
    let items = [
        item("plc_a01", What::Model("plc_a01".into())),
        item("human", What::Creature(CreatureLook::new(6))),
    ];
    let mut opts = Options {
        shot: Shot { size: (64, 64), ..Default::default() },
        out: out.clone(),
        title: "verify".into(),
        incremental: true,
        verify: false,
    };
    let first = run(&mut lib, &gpu, &items, &opts, &mut |_, _, _| {}).unwrap();
    assert!(first.entries.iter().all(|e| e.rendered && e.error.is_none()), "{:?}", first.entries);
    let kept = run(&mut lib, &gpu, &items, &opts, &mut |_, _, _| {}).unwrap();
    assert!(kept.entries.iter().all(|e| !e.rendered), "unchanged inputs keep their pictures");
    opts.verify = true;
    let verified = run(&mut lib, &gpu, &items, &opts, &mut |_, _, _| {}).unwrap();
    assert!(verified.stale.is_empty(), "drawn again, the same bytes: {:?}", verified.stale);
    let human = out.join("images/human.png");
    let good = std::fs::read(&human).unwrap();
    std::fs::copy(out.join("images/plc_a01.png"), &human).unwrap();
    let caught = run(&mut lib, &gpu, &items, &opts, &mut |_, _, _| {}).unwrap();
    assert_eq!(caught.stale, ["human"]);
    assert_eq!(std::fs::read(&human).unwrap(), good, "drawn anew");
    let _ = std::fs::remove_dir_all(&out);
}
