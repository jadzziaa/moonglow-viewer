//! Galleries of the game's models and creatures: their keys and
//! `--verify-cache`.

use mg_core::ResType;
use mg_resman::{GameInstall, ResKey};
use mgv_gallery::{Drawn, Frame, Item, Options, Source, What, input_hash, run};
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
    Item { id: id.into(), label: id.into(), group: None, what, frame: Default::default() }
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
    let before = input_hash(&lib, &creature, &shot, None, &drawn);
    let preview = subject::creature_preview(&lib, &look).unwrap();
    let part = preview.parts.iter().find(|p| p.model != preview.base.model).expect("a part");
    let key = ResKey::parse(&part.model, ResType::MDL).unwrap();
    let mut bytes = lib.get(&key).expect("the part's model").into_owned();
    bytes.extend_from_slice(b"\n");
    let dir = scratch("creature");
    std::fs::write(dir.join(format!("{}.mdl", part.model)), bytes).unwrap();
    lib.add_folder(&dir);
    assert_ne!(input_hash(&lib, &creature, &shot, None, &drawn), before, "{} changed", part.model);
    let other = item("dwarf", What::Creature(CreatureLook::new(0)));
    assert_ne!(input_hash(&lib, &other, &shot, None, &drawn), before, "another row");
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
        animation: None,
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

/// A blueprint's key follows its parts as a creature's does. (No GPU.)
#[test]
fn a_blueprint_s_key_follows_its_parts() {
    let root = mg_testkit::corpus!();
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let input = "nw_bandit001.utc";
    let bandit = item("bandit", What::Blueprint(input.into()));
    let (shot, drawn) = (Shot::default(), Drawn::new("test"));
    let before = input_hash(&lib, &bandit, &shot, None, &drawn);
    let data = lib.get(&ResKey::from_filename(input).unwrap()).unwrap().into_owned();
    let preview = subject::blueprint_preview(&lib, ResType::UTC, input, &data).unwrap();
    let part = preview.parts.iter().find(|p| p.model != preview.base.model).expect("a part");
    let key = ResKey::parse(&part.model, ResType::MDL).unwrap();
    let mut bytes = lib.get(&key).expect("the part's model").into_owned();
    bytes.extend_from_slice(b"\n");
    let dir = scratch("blueprint");
    std::fs::write(dir.join(format!("{}.mdl", part.model)), bytes).unwrap();
    lib.add_folder(&dir);
    assert_ne!(input_hash(&lib, &bandit, &shot, None, &drawn), before, "{} changed", part.model);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A gallery from a list, then one from its manifest: the same cameras and
/// the same pictures; a model changed under a recorded camera keeps the
/// camera; a boxed item's kept picture verifies.
#[test]
fn a_gallery_from_a_manifest_keeps_its_cameras() {
    let root = mg_testkit::corpus!();
    mg_testkit::gpu::hold();
    let Some(gpu) = mg_render::Gpu::headless() else {
        eprintln!("skipped: no GPU adapter");
        return;
    };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let dir = scratch("list");
    let list = dir.join("sweep.txt");
    std::fs::write(&list, "plc_a01 -1 -1 0 1 1 2\nnw_bandit001.utc\nappearance:6\n").unwrap();
    let items = mgv_gallery::select(&mut lib, &Source::List(list)).unwrap();
    let opts = |out: &str| Options {
        shot: Shot { size: (64, 64), ..Default::default() },
        animation: None,
        out: dir.join(out),
        title: out.into(),
        incremental: true,
        verify: false,
    };
    let a = run(&mut lib, &gpu, &items, &opts("a"), &mut |_, _, _| {}).unwrap();
    assert!(a.entries.iter().all(|e| e.error.is_none() && e.camera.is_some()), "{:?}", a.entries);
    let again = mgv_gallery::select(&mut lib, &Source::List(dir.join("a/manifest.json"))).unwrap();
    assert!(again.iter().all(|i| matches!(i.frame, Frame::Camera(_))));
    let b = run(&mut lib, &gpu, &again, &opts("b"), &mut |_, _, _| {}).unwrap();
    for (x, y) in a.entries.iter().zip(&b.entries) {
        assert_eq!((&x.item.id, x.camera), (&y.item.id, y.camera));
        let png = |d: &str, e: &mgv_gallery::Entry| {
            std::fs::read(dir.join(d).join(e.image.as_ref().unwrap())).unwrap()
        };
        assert!(png("a", x) == png("b", y), "{}: the same picture", x.item.id);
    }
    // Another model under the placeable's name: drawn anew, from the same
    // camera.
    let other = lib.resman().list(ResType::MDL).into_iter().map(|r| r.to_lowercase().to_string());
    let other = other.filter(|n| n.starts_with("plc_") && n != "plc_a01").min().unwrap();
    let model = lib.get(&ResKey::parse(&other, ResType::MDL).unwrap()).unwrap().into_owned();
    let over = dir.join("over");
    std::fs::create_dir_all(&over).unwrap();
    std::fs::write(over.join("plc_a01.mdl"), &model).unwrap();
    lib.add_folder(&over);
    let c = run(&mut lib, &gpu, &again, &opts("b"), &mut |_, _, _| {}).unwrap();
    assert!(c.entries[0].rendered, "{other} drawn in its place");
    assert_eq!(c.entries[0].camera, a.entries[0].camera);
    let boxed =
        run(&mut lib, &gpu, &items, &Options { verify: true, ..opts("a") }, &mut |_, _, _| {});
    assert!(boxed.unwrap().stale.is_empty(), "boxed and subject-framed pictures verify");
    let _ = std::fs::remove_dir_all(&dir);
}
