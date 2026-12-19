//! The stage: authored models (no game needed) and the game's own.

use std::path::PathBuf;

use glam::{Mat4, Vec3};
use mg_resman::GameInstall;
use mgv_library::Library;
use mgv_stage::camera::View;
use mgv_stage::{Mode, OrbitCamera, Placement, Play, PlayMode, Stage, Then, Viewport};

/// A one-triangle model with a 1 s animation moving its mesh up 1 m, and a
/// `hook` dummy at (0, 0, 2).
const MOVER: &str = "newmodel mover\nsetsupermodel mover NULL\nclassification character\n\
beginmodelgeom mover\n\
node dummy mover\n  parent NULL\nendnode\n\
node trimesh tri\n  parent mover\n  diffuse 1 1 1\n  verts 3\n    0 0 0\n    1 0 0\n    0 1 0\n\
  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
node dummy hook\n  parent mover\n  position 0 0 2\nendnode\n\
endmodelgeom mover\n\
newanim rise mover\n  length 1\n  transtime 0\n\
  node dummy mover\n    parent NULL\n  endnode\n\
  node trimesh tri\n    parent mover\n    positionkey\n      0 0 0 0\n      1 0 0 1\n    endlist\n  endnode\n\
doneanim rise mover\n\
donemodel mover\n";

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mgv-stage-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn gpu() -> Option<mg_render::Gpu> {
    mg_testkit::gpu::hold();
    let gpu = mg_render::Gpu::headless();
    if gpu.is_none() {
        eprintln!("skipped: no GPU adapter");
    }
    gpu
}

#[test]
fn animation_play_once_holds_the_last_frame() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("once");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let id = stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    let tri = stage.actor(id).unwrap().model.model.node("tri").unwrap();
    let height = |s: &Stage| s.actor(id).unwrap().pose()[tri].w_axis.z;

    stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Once);
    stage.step(&lib, 0.0);
    assert!(height(&stage).abs() < 1e-4);
    stage.step(&lib, 0.5);
    assert!((height(&stage) - 0.5).abs() < 1e-3, "{}", height(&stage));
    stage.step(&lib, 2.0);
    assert!((height(&stage) - 1.0).abs() < 1e-3, "held at the end: {}", height(&stage));

    // Looping wraps instead.
    stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Loop);
    stage.step(&lib, 1.25);
    assert!((height(&stage) - 0.25).abs() < 1e-3, "{}", height(&stage));

    // Paused: time stands still.
    stage.actor_mut(id).unwrap().player.set_playing(false);
    stage.step(&lib, 0.5);
    assert!((height(&stage) - 0.25).abs() < 1e-3);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A preview is drawn through the toolset's `Composed`, posed by its
/// base's player: paused, a time set by hand (the Timeline's scrub) moves
/// it there, with no blend.
#[test]
fn a_preview_paused_goes_where_it_is_seeked() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("seek");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let added = stage.add_preview(&lib, &mg_preview::Preview::model("mover"), Mat4::IDENTITY);
    let base = added.unwrap().base;
    let tri = stage.actor(base).unwrap().model.model.node("tri").unwrap();
    let height = |s: &Stage| s.actor(base).unwrap().pose()[tri].w_axis.z;
    fn player(s: &mut Stage, id: mgv_stage::ActorId) -> &mut mgv_stage::Player {
        &mut s.actor_mut(id).unwrap().player
    }
    player(&mut stage, base).play(Some("rise"), PlayMode::Loop);
    player(&mut stage, base).set_playing(false);
    stage.step(&lib, 0.25);
    assert!(height(&stage).abs() < 1e-4, "paused: {}", height(&stage));
    player(&mut stage, base).seek(0.75);
    stage.step(&lib, 0.25);
    assert!((height(&stage) - 0.75).abs() < 1e-3, "seeked: {}", height(&stage));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sequences_move_on_to_the_next_animation() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("sequence");
    let two = MOVER.replace("donemodel mover", "")
        + "newanim sink mover\n  length 2\n  transtime 0\n\
  node dummy mover\n    parent NULL\n  endnode\n\
  node trimesh tri\n    parent mover\n    positionkey\n      0 0 0 0\n      2 0 0 -2\n    endlist\n  endnode\n\
doneanim sink mover\ndonemodel mover\n";
    std::fs::write(dir.join("mover.mdl"), two).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let id = stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    let plays = vec![Play::new("rise", Mode::Once(Then::Hold)), Play::new("sink", Mode::Loop)];
    stage.actor_mut(id).unwrap().player.sequence(plays);
    stage.step(&lib, 1.5);
    let a = stage.actor(id).unwrap();
    assert_eq!(a.current().map(|(n, _)| n), Some("sink"));
    assert!((a.current().unwrap().1 - 0.5).abs() < 1e-4);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn attached_actors_follow_their_node() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("attach");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    std::fs::write(dir.join("rider.mdl"), MOVER.replace("mover", "rider")).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let base = stage.add_model(&lib, "mover", Mat4::from_translation(Vec3::X * 10.0)).unwrap();
    let hook = stage.actor(base).unwrap().model.model.node("hook");
    let rider = lib.model("rider").unwrap();
    let actor = stage.actor_for(
        &lib,
        "rider",
        rider,
        Placement::On { parent: base, node: hook, scale: 2.0, follow: true },
    );
    let rider = stage.add(actor);
    stage.step(&lib, 0.0);
    let w = stage.actor(rider).unwrap().world();
    assert!((w.w_axis.truncate() - Vec3::new(10.0, 0.0, 2.0)).length() < 1e-4, "{w}");
    assert!((w.x_axis.length() - 2.0).abs() < 1e-4);
    let (min, max) = stage.bounds().unwrap();
    assert!(min.x >= 10.0 - 1e-4 && max.x <= 12.0 + 1e-4, "{min} {max}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reload_keeps_the_animation() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("reload");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let id = stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Loop);
    stage.step(&lib, 0.25);
    assert_eq!(stage.reload(&lib), 0, "nothing changed");

    // An unsaved edit adds a node.
    let key = mg_resman::ResKey::parse("mover", mg_core::ResType::MDL).unwrap();
    let edited = MOVER.replace(
        "endmodelgeom mover",
        "node dummy extra\n  parent mover\nendnode\nendmodelgeom mover",
    );
    lib.set_buffer(key, Some(edited.into_bytes().into()));
    assert_eq!(stage.reload(&lib), 1);
    let a = stage.actor(id).unwrap();
    assert!(a.model.model.node("extra").is_some());
    assert_eq!(a.player.animation(), Some("rise"));
    assert!((a.player.time() - 0.25).abs() < 1e-6);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn renders_offscreen() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("render");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu.clone());
    stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    stage.settle(&lib, 0.0, 30.0);
    let mut cam = OrbitCamera::default();
    cam.set_view(View::Top);
    let (min, max) = stage.bounds().unwrap();
    cam.frame(min, max);
    let mut vp = Viewport::new(&gpu);
    let camera = cam.camera();
    let scene = stage.scene(camera.view());
    let img = vp.image(&gpu, lib.resman(), &scene, &camera, (64, 64));
    assert_eq!((img.width, img.height), (64, 64));
    // The triangle covers a fifth of the frame (framed by its bounding
    // sphere); the rest is background.
    let bg = stage.lighting.background.map(|c| (c * 255.0).round() as i32);
    let lit = img
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| (0..3).any(|i| (i32::from(p[i]) - bg[i]).abs() > 20))
        .count();
    let share = lit as f32 / (64.0 * 64.0);
    assert!((0.1..0.6).contains(&share), "{share}");
    let png = mgv_stage::render::png_bytes(&img);
    assert_eq!(&png[1..4], b"PNG");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A game placeable with emitters and an explosion: particles appear once
/// it has run a while, and two runs give the same image.
#[test]
fn game_emitters_render_the_same_twice() {
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let render = || {
        let mut stage = Stage::new(gpu.clone());
        let id = stage.add_model(&lib, "plc_a01", Mat4::IDENTITY).unwrap();
        let anims: Vec<String> =
            stage.actor(id).unwrap().animations.names().map(str::to_string).collect();
        assert!(!anims.is_empty());
        stage.settle(&lib, 1.0, 30.0);
        let mut cam = OrbitCamera::default();
        let (min, max) = stage.bounds().unwrap();
        cam.frame(min, max);
        let camera = cam.camera();
        let scene = stage.scene(camera.view());
        let mut vp = Viewport::new(&gpu);
        vp.image(&gpu, lib.resman(), &scene, &camera, (128, 128))
    };
    let (a, b) = (render(), render());
    assert!(a.data == b.data, "deterministic");
}

/// Every `visualeffects.2da` row with a model applies to a stand-in human
/// and steps a second without error; most models are found.
#[test]
fn every_visual_effect_applies() {
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let effects = mgv_stage::vfx::table(&lib);
    assert!(effects.len() > 400, "{} effects", effects.len());
    let mut stage = Stage::new(gpu);
    let look = mgv_stage::subject::CreatureLook::new(6);
    let mut missing = Vec::new();
    for chunk in effects.chunks(40) {
        let shown = mgv_stage::subject::show_creature(&mut stage, &lib, &look).unwrap();
        for e in chunk {
            for size in [1, 3, 5] {
                let applied =
                    mgv_stage::vfx::apply(&mut stage, &lib, shown.base, shown.target, e, size)
                        .unwrap();
                missing.extend(applied.missing.iter().map(|m| format!("{}: {m}", e.label)));
            }
        }
        stage.settle(&lib, 1.0, 10.0);
        assert!(stage.bounds_with_particles().is_some());
    }
    missing.sort();
    missing.dedup();
    eprintln!("{} effects; models not found: {missing:?}", effects.len());
    assert!(missing.len() < 20, "{} missing", missing.len());
}

#[test]
fn a_new_animation_blends_in_over_its_transtime() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("transition");
    let two = MOVER.replace("donemodel mover", "")
        + "newanim lift mover\n  length 1\n  transtime 0.5\n\
  node dummy mover\n    parent NULL\n  endnode\n\
  node trimesh tri\n    parent mover\n    positionkey\n      0 0 0 2\n      1 0 0 2\n    endlist\n  endnode\n\
doneanim lift mover\ndonemodel mover\n";
    std::fs::write(dir.join("mover.mdl"), two).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let id = stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    let tri = stage.actor(id).unwrap().model.model.node("tri").unwrap();
    let height = |s: &Stage| s.actor(id).unwrap().pose()[tri].w_axis.z;
    stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Once);
    stage.step(&lib, 0.0);
    stage.step(&lib, 2.0);
    assert!((height(&stage) - 1.0).abs() < 1e-3, "{}", height(&stage));
    // From 1 m to lift's 2 m over half a second.
    stage.actor_mut(id).unwrap().player.play(Some("lift"), PlayMode::Loop);
    stage.step(&lib, 0.25);
    assert!((height(&stage) - 1.5).abs() < 1e-3, "halfway: {}", height(&stage));
    stage.step(&lib, 0.5);
    assert!((height(&stage) - 2.0).abs() < 1e-3, "{}", height(&stage));
    // No transtime: at once.
    stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Once);
    stage.step(&lib, 0.25);
    assert!((height(&stage) - 0.25).abs() < 1e-3, "{}", height(&stage));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Overlays are tested against the scene's depths: hidden parts faint,
/// others full, x-ray ones over everything.
#[test]
fn overlays_show_faintly_where_the_scene_hides_them() {
    use mgv_stage::overlay::{HIDDEN_ALPHA, Overlay};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("overlay");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu.clone());
    stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    stage.settle(&lib, 0.0, 30.0);
    stage.lighting.background = [0.0; 3];
    let mut cam = OrbitCamera::default();
    cam.set_view(View::Top);
    cam.frame(Vec3::new(-1.0, -1.0, 0.0), Vec3::new(2.0, 2.0, 0.0));
    let camera = cam.camera();
    let mut vp = Viewport::new(&gpu);
    let size = 128;
    vp.draw(&gpu, lib.resman(), &stage.scene(camera.view()), &camera, (size, size));
    // A green band under the triangle (z −0.5) across it, and a red one
    // over everything at y 0.6.
    let band = |o: &mut Overlay, y: f32, z: f32, color: [f32; 4], xray: bool| {
        let (a, b, c, d) = (
            Vec3::new(-1.0, y - 0.05, z),
            Vec3::new(2.0, y - 0.05, z),
            Vec3::new(2.0, y + 0.05, z),
            Vec3::new(-1.0, y + 0.05, z),
        );
        if xray {
            for k in -4..=4 {
                let dy = k as f32 * 0.01;
                o.xray_line(a + Vec3::Y * (0.05 + dy), b + Vec3::Y * (0.05 + dy), color);
            }
        } else {
            o.triangle(a, b, c, color);
            o.triangle(a, c, d, color);
        }
    };
    let mut overlay = Overlay::default();
    band(&mut overlay, 0.2, -0.5, [0.0, 1.0, 0.0, 1.0], false);
    band(&mut overlay, 0.6, 0.5, [1.0, 0.0, 0.0, 1.0], true);
    // The grid's kind: a blue line under the triangle at y 0.3, hidden there.
    for k in -4..=4 {
        let y = 0.3 + k as f32 * 0.01;
        overlay.culled_line(
            Vec3::new(-1.0, y, -0.5),
            Vec3::new(2.0, y, -0.5),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    vp.draw_overlay(&gpu, &overlay, &camera);
    let img = gpu.read_rgba(&vp.current().unwrap().color);
    let view_proj = camera.projection(1.0) * camera.view();
    let px = |p: Vec3| {
        let n = view_proj.project_point3(p);
        let (x, y) =
            (((n.x + 1.0) * 0.5 * size as f32) as u32, ((1.0 - n.y) * 0.5 * size as f32) as u32);
        let i = ((y * size + x) * 4) as usize;
        [img.data[i], img.data[i + 1], img.data[i + 2]]
    };
    let outside = px(Vec3::new(-0.5, 0.2, -0.5));
    let under = px(Vec3::new(0.3, 0.2, -0.5));
    let tri = px(Vec3::new(0.3, 0.4, 0.0));
    eprintln!("band outside {outside:?}, under the triangle {under:?}, triangle {tri:?}");
    assert_eq!(outside, [0, 255, 0], "full where nothing hides it");
    let faint = |c: u8, over: u8| {
        (f32::from(over) * (1.0 - HIDDEN_ALPHA) + f32::from(c) * HIDDEN_ALPHA).round()
    };
    assert!((f32::from(under[1]) - faint(255, tri[1])).abs() <= 2.0, "faint under the triangle");
    assert!((f32::from(under[0]) - faint(0, tri[0])).abs() <= 2.0);
    assert_eq!(px(Vec3::new(0.2, 0.6, 0.0))[0], 255, "x-ray over the triangle");
    assert_eq!(px(Vec3::new(-0.5, 0.3, -0.5)), [0, 0, 255], "culled lines show in the open");
    assert_eq!(px(Vec3::new(0.3, 0.3, -0.5)), tri, "and not at all behind the model");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Views are taken from the model's front: placeables face −Y (their doors,
/// locks, seats and glass are there), creatures +Y.
#[test]
fn views_are_taken_from_the_models_front() {
    use mg_core::ResType;
    use mgv_stage::headless::Shot;
    use mgv_stage::subject;
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let mut stage = Stage::new(gpu);
    let mut front = |name: &str| {
        let key = mg_resman::ResKey::parse(name, ResType::MDL).unwrap();
        subject::show(&mut stage, &lib, &lib.open_resource(key).unwrap()).unwrap();
        let eye = Shot::default().camera(&stage).camera().eye;
        (stage.front.to_degrees().round(), eye)
    };
    let (armoire, eye) = front("plc_a01");
    assert_eq!(armoire, -90.0);
    assert!(eye.y < 0.0, "the default view shows its doors: {eye}");
    // A standing mirror's glass faces −Y (its use point is behind it).
    assert_eq!(front("px2_d04").0, -90.0);
    assert_eq!(front("c_badger").0, 90.0);
    assert_eq!(front("tcn01_a01_01").0, 90.0, "tiles as they are");
}

/// A 2 m panel facing −Y with no ambient colour (as many exported models
/// have): out of the sun it is black whatever the area's ambient light.
const PANEL: &str = "newmodel panel\nsetsupermodel panel NULL\nclassification character\n\
beginmodelgeom panel\n\
node dummy panel\n  parent NULL\nendnode\n\
node trimesh face\n  parent panel\n  ambient 0 0 0\n  diffuse 1 1 1\n  verts 4\n\
    -1 0 0\n    1 0 0\n    1 0 2\n    -1 0 2\n\
  faces 2\n    0 1 2 1 0 0 0 0\n    0 2 3 1 0 0 0 0\nendnode\n\
endmodelgeom panel\n\
donemodel panel\n";

/// The key light lights what the camera sees: a panel with no ambient
/// colour, facing away from the studio sun, is black without it and lit
/// with it.
#[test]
fn the_key_light_lights_the_side_in_view() {
    use mgv_stage::headless::{self, Shot};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("keylight");
    std::fs::write(dir.join("panel.mdl"), PANEL).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("panel.mdl")).unwrap();
    let mut stage = Stage::new(gpu.clone());
    stage.add_model(&lib, "panel", Mat4::IDENTITY).unwrap();
    let mut vp = Viewport::new(&gpu);
    // From −Y, level: the panel fills the middle of the picture; the sun
    // shines on its back.
    let mut centre = |key_light: f32| {
        let shot = Shot {
            size: (64, 64),
            yaw: Some(-90.0),
            pitch: Some(0.0),
            background: Some([0.5, 0.5, 0.5]),
            key_light,
            ..Shot::default()
        };
        let img = headless::still(&mut stage, &mut vp, &lib, &shot);
        let p = &img.data[(32 * 64 + 32) * 4..][..3];
        p.iter().map(|&c| u32::from(c)).sum::<u32>() / 3
    };
    let dark = centre(0.0);
    let lit = centre(0.3);
    assert!(dark < 20, "out of the sun, no ambient: black ({dark})");
    assert!(lit > 100, "the key light reaches it ({lit})");
    assert!(centre(0.6) > lit, "stronger with more");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An object with PLT colours takes the PLT of a name that is also a TGA:
/// a dwarf's head is coloured by its skin, not the TGA's gray.
#[test]
fn coloured_parts_take_the_plt() {
    use mg_render::{Assets, colored_name};
    let root = mg_testkit::corpus!();
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let texture = |name: &str| Assets::texture(lib.resman(), name);
    let pixels = |colors: [u8; 10]| {
        let t = texture(&colored_name("pmd0_head001", colors)).unwrap();
        t.texture.to_rgba().data
    };
    assert_ne!(pixels([0; 10]), pixels([20; 10]), "the skin colour shows");
    // Without colours, the toolset's lookup as before (the TGA).
    assert!(texture("pmd0_head001").is_some());
}

/// A body part whose texture names nothing takes the texture of its own
/// name; names that resolve, and models that are not body parts, are left.
#[test]
fn parts_fall_back_to_their_own_names_texture() {
    use mgv_stage::textures::part_fallbacks;
    let root = mg_testkit::corpus!();
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let of = |name: &str| part_fallbacks(lib.resman(), &lib.model(name).unwrap(), name);
    // pfh0_belt063 names `beltmerged`, which does not exist.
    let belt = of("pfh0_belt063");
    assert_eq!(belt.get("beltmerged").map(String::as_str), Some("pfh0_belt063"), "{belt:?}");
    // A dwarf's hand names a human's texture, which exists: kept.
    assert!(of("pmd0_handl001").is_empty());
    assert!(of("plc_a01").is_empty());
}

/// A PLT on a model shows its colors: a base model's stand-in body does,
/// a placeable has none.
#[test]
fn plt_models_are_told_apart_and_take_colors() {
    use mgv_stage::textures::uses_plt;
    let root = mg_testkit::corpus!();
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let of = |name: &str| uses_plt(lib.resman(), &lib.model(name).unwrap(), None);
    assert!(of("a_halforc"));
    assert!(!of("plc_a01"));
    // The belt's own texture, a PLT, through its replacement only.
    let belt = lib.model("pfh0_belt063").unwrap();
    assert!(!uses_plt(lib.resman(), &belt, None));
    let renamed = mgv_stage::textures::part_fallbacks(lib.resman(), &belt, "pfh0_belt063");
    assert!(uses_plt(lib.resman(), &belt, Some(&renamed)));

    let Some(gpu) = gpu() else { return };
    let mut stage = Stage::new(gpu.clone());
    let mut viewport = Viewport::new(&gpu);
    let opened = lib.open_input("a_halforc").unwrap();
    let shown = mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
    let shot = mgv_stage::headless::Shot { size: (128, 128), ..Default::default() };
    let plain = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
    stage.actor_mut(shown.base).unwrap().look.colors = Some([60; 10]);
    let colored = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
    assert_ne!(plain.data, colored.data, "the colors show");
    // A shot's colors are for what has none: the same picture from them,
    // and what has its own keeps them.
    let with = mgv_stage::headless::Shot { plt_colors: Some([60; 10]), ..shot.clone() };
    stage.actor_mut(shown.base).unwrap().look.colors = None;
    let by_shot = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &with);
    assert_eq!(by_shot.data, colored.data);
    stage.actor_mut(shown.base).unwrap().look.colors = Some([0; 10]);
    let own = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
    let own_with = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &with);
    assert_eq!(own_with.data, own.data, "its own colors stay");
    assert_ne!(own.data, colored.data);
}

/// A shot of the shadow casters draws them, not the model's visible
/// meshes; one without a caster is empty.
#[test]
fn casters_show_in_place_of_the_model() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("casters");
    let caster = "node trimesh shell\n  parent mover\n  render 0\n  shadow 1\n  verts 3\n    \
                  0 0 0\n    1 0 0\n    0 0 1\n  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n";
    let with = MOVER.replace("endmodelgeom mover", &format!("{caster}endmodelgeom mover"));
    std::fs::write(dir.join("with.mdl"), with.replace("mover", "with")).unwrap();
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    let mut blue = |file: &str, casters: bool| {
        let mut stage = Stage::new(gpu.clone());
        let mut viewport = Viewport::new(&gpu);
        let opened = lib.open_file(&dir.join(file)).unwrap();
        mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
        let shot = mgv_stage::headless::Shot { size: (96, 96), casters, ..Default::default() };
        let img = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
        // Pixels bluer than they are red: the casters' colour.
        img.data.as_chunks::<4>().0.iter().filter(|p| p[2] > p[0].saturating_add(60)).count()
    };
    assert_eq!(blue("with.mdl", false), 0, "the white mesh, no caster");
    assert!(blue("with.mdl", true) > 50, "the caster, in blue");
    assert_eq!(blue("mover.mdl", true), 0, "no caster: nothing");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A torch-bearer, as the toolset's previews and the client draw him
/// (`part_emitters_torch_light`): his overlay (`torchl`) raises the arm it
/// keys over his idle, which keys the rest, and a worn robe's arm bone
/// with it; his light is the effect model's light as its animation ends
/// (`fx_light_clr`'s `Yello_20m`: the color 1.75, 1.5, 1 and radius 13.3),
/// at his `headconjure` and the offset from there, casting shadows as the
/// effect says. Without the overlay the arm stays down; an effect whose
/// model is missing gives no light.
#[test]
fn a_torch_bearer_raises_his_arm_and_lights_around_him() {
    let Some(gpu) = gpu() else { return };
    let key = |anim: &str, node: &str, z: f32| {
        format!(
            "newanim {anim} base\n  length 2\n  transtime 0\n  animroot base\n\
             node dummy base\n  parent NULL\nendnode\n\
             node dummy {node}\n  parent base\n  positionkey 2\n    0 0 0 {z}\n    2 0 0 {z}\n\
             endnode\ndoneanim {anim} base\n"
        )
    };
    let base = format!(
        "newmodel base\nsetsupermodel base NULL\nclassification character\n\
         beginmodelgeom base\nnode dummy base\n  parent NULL\nendnode\n\
         node dummy lhand\n  parent base\n  position 0 0 1\nendnode\n\
         node dummy head_g\n  parent base\n  position 0 0 1.5\nendnode\n\
         node dummy headconjure\n  parent base\n  position 0 0.1 2\nendnode\n\
         endmodelgeom base\n{}{}donemodel base\n",
        key("pause1", "head_g", 1.6),
        key("torchl", "lhand", 1.8),
    );
    let robe = "newmodel robe\nsetsupermodel robe NULL\nclassification character\n\
        beginmodelgeom robe\nnode dummy robe\n  parent NULL\nendnode\n\
        node dummy lhand\n  parent robe\n  position 0 0 1\nendnode\n\
        endmodelgeom robe\ndonemodel robe\n";
    let fx = "newmodel fx\nsetsupermodel fx NULL\nclassification effect\n\
        beginmodelgeom fx\nnode dummy fx\n  parent NULL\nendnode\n\
        node light glow\n  parent fx\n  position 0 0 0\n  radius 50\n  color 0 0 0\n\
          shadow 0\nendnode\nendmodelgeom fx\n\
        newanim Yello_20m fx\n  length 0.3\n  transtime 0\n  animroot fx\n\
        node dummy fx\n  parent NULL\nendnode\n\
        node light glow\n  parent fx\n  colorkey 1\n    0.3 1.75 1.5 1\n\
          radiuskey 2\n    0 0\n    0.3 13.3\nendnode\ndoneanim Yello_20m fx\n\
        donemodel fx\n";
    let dir = scratch("torch");
    std::fs::write(dir.join("base.mdl"), base).unwrap();
    std::fs::write(dir.join("robe.mdl"), robe).unwrap();
    std::fs::write(dir.join("fx.mdl"), fx).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("base.mdl")).unwrap();
    let light = mg_preview::EffectLight {
        model: "fx".into(),
        animation: "yello_20m".into(),
        shadows: true,
        attach: Some("headconjure".into()),
        offset: Vec3::new(0.0, 0.75, 0.6),
    };
    let mut robe = mg_preview::Preview::model("robe").base;
    robe.animated = true;
    let preview = mg_preview::Preview {
        parts: vec![robe],
        idle: Some("pause1".into()),
        overlay: Some("torchl".into()),
        effect_lights: vec![light.clone()],
        ..mg_preview::Preview::model("base")
    };
    let at = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0));
    let z = |stage: &Stage, id, node: &str| {
        let a = stage.actor(id).unwrap();
        let i = a.model.model.node(node).unwrap();
        a.pose()[i].w_axis.z
    };
    let mut stage = Stage::new(gpu);
    let added = stage.add_preview(&lib, &preview, at).unwrap();
    assert!(added.missing.is_empty(), "{:?}", added.missing);
    stage.step(&lib, 0.5);
    let (base, worn) = (added.base, added.parts[0]);
    assert_eq!((z(&stage, base, "lhand"), z(&stage, base, "head_g")), (1.8, 1.6));
    assert_eq!(z(&stage, worn, "lhand"), 1.8, "the robe's arm with it");
    let lights = stage.actor(base).unwrap().lights().to_vec();
    assert_eq!(lights.len(), 1, "{lights:?}");
    let l = lights[0];
    assert!(l.position.abs_diff_eq(Vec3::new(10.0, 0.85, 2.6), 1e-5), "{l:?}");
    let linear = (Vec3::new(1.75, 1.5, 1.0) / 1.75).powf(2.2);
    assert!(l.color.abs_diff_eq(linear, 1e-5) && (l.cutoff - 13.3 * 2.0 * 1.75).abs() < 1e-3);
    assert!(l.casts_shadows);
    // Without the overlay, the arm down; without the effect's model, no light.
    stage.clear();
    let missing = mg_preview::EffectLight { model: "none".into(), ..light };
    let plain = mg_preview::Preview { overlay: None, effect_lights: vec![missing], ..preview };
    let added = stage.add_preview(&lib, &plain, at).unwrap();
    stage.step(&lib, 0.5);
    assert_eq!(z(&stage, added.base, "lhand"), 1.0);
    assert!(stage.actor(added.base).unwrap().lights().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A body 1.8 m tall (a triangle from its feet to its head) with a left
/// hand and a head to hang parts from.
const HOLDER: &str = "newmodel base\nsetsupermodel base NULL\nclassification character\n\
beginmodelgeom base\nnode dummy base\n  parent NULL\nendnode\n\
node trimesh body\n  parent base\n  diffuse 1 1 1\n  verts 3\n    -0.3 0 0\n    0.3 0 0\n    0 0 1.8\n\
  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
node dummy lhand\n  parent base\n  position 0 0 1\nendnode\n\
node dummy head\n  parent base\n  position 0 0 1.8\nendnode\n\
endmodelgeom base\ndonemodel base\n";

/// A torch: a flame emitter born at no rate at rest, keyed to 10 a second
/// by its `equip` (as `it_torch_000`'s).
const TORCH: &str = "newmodel torch\nsetsupermodel torch NULL\nclassification item\n\
        beginmodelgeom torch\nnode dummy torch\n  parent NULL\nendnode\n\
        node emitter flame\n  parent torch\n  update Fountain\n  render Normal\n\
          blend Lighten\n  texture flame\n  xgrid 1\n  ygrid 1\n  position 0 0 0.3\n\
          colorStart 1 1 1\n  colorEnd 1 1 1\n  alphaStart 1\n  alphaEnd 0\n\
          sizeStart 0.1\n  sizeEnd 0.5\n  birthrate 0\n  lifeExp 2\n  velocity 1\n\
          spread 0.2\nendnode\nendmodelgeom torch\n\
        newanim equip torch\n  length 0.1\n  transtime 0\n  animroot torch\n\
        node dummy torch\n  parent NULL\nendnode\n\
        node emitter flame\n  parent torch\n  birthratekey 2\n    0 0\n    0.1 10\nendnode\n\
        doneanim equip torch\ndonemodel torch\n";

/// A held item's emitters stand as its `equip` animation leaves them, as
/// the client keys them (`part_emitters`): a torch's flame is born at no
/// rate at rest (`it_torch_000`'s birthrate 0) and only its `equip` keys
/// one, so held and keyed by nothing it showed no flame. The same item
/// not held (a helmet's place) keeps its model's own rate.
#[test]
fn a_held_torch_burns() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("held");
    std::fs::write(dir.join("base.mdl"), HOLDER).unwrap();
    std::fs::write(dir.join("torch.mdl"), TORCH).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("base.mdl")).unwrap();
    let burns = |attach: &str| {
        let mut part = mg_preview::Preview::model("torch").base;
        part.item = true;
        part.attach = Some(attach.into());
        let preview =
            mg_preview::Preview { parts: vec![part], ..mg_preview::Preview::model("base") };
        let mut stage = Stage::new(gpu.clone());
        let added = stage.add_preview(&lib, &preview, Mat4::IDENTITY).unwrap();
        assert!(added.missing.is_empty(), "{:?}", added.missing);
        for _ in 0..30 {
            stage.step(&lib, 1.0 / 30.0);
        }
        stage.actor(added.parts[0]).unwrap().particles_live()
    };
    assert!(burns("lhand"), "held in the left hand, its flame");
    assert!(!burns("head"), "not held, its model's own rate (none)");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Pictures are framed as the toolset frames a preview: on the drawn
/// meshes, particles counting only where no mesh is drawn. A torch-bearer
/// is framed as without his torch's flame (rising over his 1.8 m);
/// an effect made of particles alone is framed on them.
#[test]
fn framing_takes_particles_only_where_nothing_else_is_drawn() {
    let Some(gpu) = gpu() else { return };
    let fog = "newmodel fog\nsetsupermodel fog NULL\nclassification effect\n\
        beginmodelgeom fog\nnode dummy fog\n  parent NULL\nendnode\n\
        node emitter puff\n  parent fog\n  update Fountain\n  render Normal\n\
          blend Normal\n  texture puff\n  xgrid 1\n  ygrid 1\n\
          colorStart 1 1 1\n  colorEnd 1 1 1\n  alphaStart 1\n  alphaEnd 1\n\
          sizeStart 0.2\n  sizeEnd 0.2\n  birthrate 20\n  lifeExp 3\n  velocity 1\n\
          spread 0.3\nendnode\nendmodelgeom fog\ndonemodel fog\n";
    let dir = scratch("framing");
    std::fs::write(dir.join("base.mdl"), HOLDER).unwrap();
    std::fs::write(dir.join("torch.mdl"), TORCH).unwrap();
    std::fs::write(dir.join("fog.mdl"), fog).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("base.mdl")).unwrap();
    let mut torch = mg_preview::Preview::model("torch").base;
    torch.item = true;
    torch.attach = Some("lhand".into());
    let preview = mg_preview::Preview { parts: vec![torch], ..mg_preview::Preview::model("base") };
    let mut stage = Stage::new(gpu.clone());
    let added = stage.add_preview(&lib, &preview, Mat4::IDENTITY).unwrap();
    for _ in 0..60 {
        stage.step(&lib, 1.0 / 30.0);
    }
    assert!(stage.actor(added.parts[0]).unwrap().particles_live());
    let flame = stage
        .scene(Mat4::IDENTITY)
        .particles
        .iter()
        .flat_map(|b| &b.vertices)
        .fold(f32::MIN, |top, v| top.max(v.pos[2]));
    assert!(flame > 1.8, "the flame rises over his head: {flame} m");
    let (_, max) = stage.bounds_with_particles().unwrap();
    assert!((max.z - 1.8).abs() < 1e-3, "framed on him alone: {max}");
    // Particles alone: framed on them.
    let mut stage = Stage::new(gpu);
    stage.add_model(&lib, "fog", Mat4::IDENTITY).unwrap();
    for _ in 0..60 {
        stage.step(&lib, 1.0 / 30.0);
    }
    let (min, max) = stage.bounds_with_particles().unwrap();
    assert!(max.z - min.z > 0.5, "the puffs, rising: {min} {max}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A robe worn by a dwarf plays the dwarf's animation at the dwarf's size
/// (its skeleton's `setanimationscale`, 0.66): it hangs from the shoulders,
/// the head above it. Played at the robe model's own scale (1) it stood at
/// a human's height, over the head, the feet below its hem.
#[test]
fn a_robe_is_worn_at_its_wearer_s_size() {
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let mut stage = Stage::new(gpu);
    // (A part: a model's preview's base.)
    let part = |model: &str| mg_preview::Preview::model(model).base;
    let mut robe = part("pmd0_robe003");
    robe.animated = true;
    let mut head = part("pmd0_head001");
    head.attach = Some("head_g".into());
    let preview = mg_preview::Preview {
        base: part("pmd0"),
        parts: vec![robe, head],
        idle: Some("pause1".into()),
        overlay: None,
        lights: Vec::new(),
        effect_lights: Vec::new(),
        animation_replace: Vec::new(),
        size: None,
    };
    let added = stage.add_preview(&lib, &preview, Mat4::IDENTITY).unwrap();
    assert!(added.missing.is_empty(), "{:?}", added.missing);
    stage.settle(&lib, 1.0, 30.0);
    // The robe's bones where the body's are (they copy the skeleton's; a
    // few centimeters apart, where the robe's own rest places differ). At
    // the robe's own scale they were half a meter and more above them.
    let height = |id, node: &str| {
        let a = stage.actor(id).unwrap();
        let i = a.model.model.node(node)?;
        Some((a.world() * a.pose()[i]).w_axis.z)
    };
    let robe_model = &stage.actor(added.parts[0]).unwrap().model.model;
    let mut compared = 0;
    for n in &robe_model.nodes {
        let (Some(body), Some(robe)) =
            (height(added.base, &n.name), height(added.parts[0], &n.name))
        else {
            continue;
        };
        assert!(
            (body - robe).abs() < 0.1,
            "{}: the body's at {body}, the robe's at {robe}",
            n.name
        );
        compared += 1;
    }
    assert!(compared >= 5, "{compared} bones of both");
}

/// A material's own programs, authored here (the game's and the haks' are
/// read from an install): a vertex program that sways the mesh along x by
/// the game's clock and an MTR parameter, and a fragment program that draws
/// an MTR's colour where an int parameter says so.
const SWAY_VS: &str = "#define SHADER_TYPE 1
uniform mat4 m_mv;
uniform mat4 m_proj;
uniform int worldtimerTimeOfDay;
uniform float fSwayStrength;
attribute vec4 vPos;
attribute vec2 vTcIn;
varying vec2 vUv;
void main ()
{
    vUv = vTcIn;
    vec4 p = vPos;
    p.x += sin(float(worldtimerTimeOfDay) * 0.001) * fSwayStrength;
    gl_Position = m_proj * (m_mv * p);
}
";
const TINT_FS: &str = "#define SHADER_TYPE 2
uniform sampler2D texUnit0;
uniform vec4 vOverrideColor;
uniform int iForceOverrideColor;
varying vec2 vUv;
void main ()
{
    vec4 t = texture2D(texUnit0, vUv);
    vec3 c = iForceOverrideColor == 1 ? vOverrideColor.rgb : t.rgb;
    gl_FragColor = vec4(c, 1.0);
}
";

/// With the game's shaders on (the default), a model whose material names
/// a program pair, all of it in a folder added to the library, is drawn by
/// that pair: in the MTR's green, and swaying as the shot's time goes on.
/// Off, Moonglow's own shader draws it, white and still.
#[test]
fn a_material_s_own_shaders_draw_it_from_a_folder() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("custom-shaders");
    std::fs::write(dir.join("mover.mdl"), MOVER.replace("diffuse 1 1 1", "bitmap swaying"))
        .unwrap();
    std::fs::write(dir.join("vs_sway.shd"), SWAY_VS).unwrap();
    std::fs::write(dir.join("fs_tint.shd"), TINT_FS).unwrap();
    std::fs::write(
        dir.join("swaying.mtr"),
        "customshaderVS vs_sway\ncustomshaderFS fs_tint\nparameter float fSwayStrength 0.5\n\
         parameter float vOverrideColor 0.0 1.0 0.0 1.0\nparameter int iForceOverrideColor 1\n",
    )
    .unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.add_folder(&dir);
    let opened = lib.open_input("mover").unwrap();
    let mut stage = Stage::new(gpu.clone());
    let mut viewport = Viewport::new(&gpu);
    mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
    let mut shoot = |time: f32, game_shaders: bool| {
        let shot = mgv_stage::headless::Shot {
            size: (96, 96),
            time,
            view: View::Top,
            game_shaders,
            ..Default::default()
        };
        let img = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
        let drawn = viewport.drawn().game;
        assert_eq!(viewport.shader_failures(), &[]);
        (img, drawn)
    };
    assert!(mgv_stage::headless::Shot::default().game_shaders, "on by default");
    let green = |img: &mg_image::Rgba| {
        img.data.as_chunks::<4>().0.iter().filter(|p| p[1] > 200 && p[0] < 60).count()
    };
    let (still, drawn) = shoot(0.0, true);
    assert_eq!(drawn, 1, "drawn by the material's programs");
    assert!(green(&still) > 50, "in the MTR's green");
    let (swayed, _) = shoot(1.5, true);
    assert_ne!(still.data, swayed.data, "it sways with the clock");
    let (own, drawn) = shoot(0.0, false);
    assert_eq!(drawn, 0);
    assert_eq!(green(&own), 0, "Moonglow's own shader: not the MTR's colour");
    assert_eq!(own.data, shoot(1.5, false).0.data, "and still");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The game's stock programs draw the game's models (every mesh of an
/// armoire, a dragon and a part-based creature), as Moonglow's own shader
/// draws them to within a level on average (its port of them: the
/// toolset's `the_game_s_lit_shaders_match_moonglow_s` holds the measure).
#[test]
fn the_game_s_programs_draw_its_models() {
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    for name in ["plc_a01", "c_drgred", "nw_guard.utc"] {
        let opened = lib.open_input(name).unwrap();
        let mut stage = Stage::new(gpu.clone());
        let mut viewport = Viewport::new(&gpu);
        mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
        let shot = mgv_stage::headless::Shot { size: (128, 128), ..Default::default() };
        let game = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
        let drawn = viewport.drawn();
        assert_eq!(viewport.shader_failures(), &[], "{name}");
        assert!(drawn.game > 0 && drawn.game == drawn.meshes, "{name}: {drawn:?}");
        let off = mgv_stage::headless::Shot { game_shaders: false, ..shot };
        let own = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &off);
        let diff: u64 =
            game.data.iter().zip(&own.data).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        let mean = diff as f64 / game.data.len() as f64;
        assert!(mean < 1.0, "{name}: mean difference {mean:.2} a channel");
    }
}

/// The gallery's picture: drawn while the game's programs are made in the
/// background, nothing comes back until none waits, and then it is the
/// picture `still` waits for (on a viewport of its own).
#[test]
fn a_picture_unwaited_is_the_still_once_whole() {
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    for name in ["plc_a01", "nw_guard.utc"] {
        let opened = lib.open_input(name).unwrap();
        let shot = mgv_stage::headless::thumbnail_shot(128);
        let mut stage = Stage::new(gpu.clone());
        let mut viewport = Viewport::new(&gpu);
        let started = std::time::Instant::now();
        let unwaited = loop {
            // (Shown again for each try, as the gallery's painter does.)
            mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
            let at =
                mgv_stage::headless::still_unwaited(&mut stage, &mut viewport, &lib, &shot, false);
            if let Some(image) = at {
                break image;
            }
            assert!(started.elapsed().as_secs() < 120, "{name}: never whole");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let mut stage = Stage::new(gpu.clone());
        let mut viewport = Viewport::new(&gpu);
        mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
        let waited = mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot);
        assert_eq!(unwaited.data, waited.data, "{name}");
    }
}

/// With the Shadow switch on, the model casts the light's shadow on a
/// ground nobody sees: the picture only darkens, somewhere beside the
/// model, and nothing else changes (the ground is the background's own
/// colour). Off (pictures' default), nothing of it is drawn.
#[test]
fn the_shadow_falls_on_an_unseen_ground() {
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let opened = lib.open_input("plc_a01").unwrap();
    let shoot = |shadow: bool| {
        let mut stage = Stage::new(gpu.clone());
        let mut viewport = Viewport::new(&gpu);
        assert!(!stage.shadow, "pictures: no shadow unless asked");
        mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
        stage.shadow = shadow;
        let shot = mgv_stage::headless::Shot { size: (160, 160), zoom: 1.6, ..Default::default() };
        mgv_stage::headless::still(&mut stage, &mut viewport, &lib, &shot)
    };
    let (off, on) = (shoot(false), shoot(true));
    let luma = |p: &[u8]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    let pairs: Vec<(u32, u32)> = off
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(on.data.as_chunks::<4>().0)
        .map(|(a, b)| (luma(a), luma(b)))
        .collect();
    let darker = pairs.iter().filter(|(a, b)| *b + 30 < *a).count();
    let lighter = pairs.iter().filter(|(a, b)| *b > *a + 6).count();
    assert!(darker > 200, "a shadow: {darker} pixels darker");
    assert_eq!(lighter, 0, "nothing lighter: the ground unseen");
}

/// A clip's framing: over the whole clip, the clip's takes in a fireball's
/// cloud as it spreads, the model's leaves it out (the bandit alone).
/// An instant effect (the fireball, type F) plays once and is gone, as the
/// game removes it; a duration effect (the globe, D) goes on. A creature
/// blueprint gives its effects its appearance's size.
#[test]
fn a_clip_is_framed_on_all_of_it_or_on_the_model() {
    use mgv_stage::headless::{Framing, Shot, clip_points};
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let opened = lib.open_input("nw_bandit001.utc").unwrap();
    let set = |row: u32| {
        let mut stage = Stage::new(gpu.clone());
        let shown = mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
        assert_eq!(shown.size, 3, "a human: medium");
        let e = mgv_stage::vfx::row(&lib, row).unwrap();
        let applied =
            mgv_stage::vfx::apply(&mut stage, &lib, shown.base, shown.target, &e, shown.size)
                .unwrap();
        (stage, applied.actors)
    };
    let shot = Shot { fps: 6.0, ..Default::default() };
    let width = |points: &[Vec3]| {
        let (min, max) =
            points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| {
                (a.min(*p), b.max(*p))
            });
        (max - min).truncate().length()
    };
    let (mut stage, effects) = set(22);
    let all = width(&clip_points(&mut stage, &lib, &shot, 12, Framing::Clip, &effects));
    let (mut stage, effects) = set(22);
    let model = width(&clip_points(&mut stage, &lib, &shot, 12, Framing::Model, &effects));
    assert!(model < 1.6, "the bandit alone: {model} m");
    assert!(all > model * 2.0, "the cloud too: {all} m against {model} m");
    // By then (2 s) the fireball's impact (5 s) still plays; at 6 s it is gone.
    stage.settle(&lib, 6.0, 6.0);
    assert!(effects.iter().all(|id| !stage.actor(*id).unwrap().visible), "an instant effect ends");
    let (mut stage, effects) = set(4);
    stage.settle(&lib, 6.0, 6.0);
    assert!(effects.iter().all(|id| stage.actor(*id).unwrap().visible), "a duration effect lasts");
}

#[test]
fn a_worn_parts_meshes_keep_their_own_materials() {
    // Head 900 has a PLT; its cap names `pmh0_head900c` (a TGA and an
    // MTR), its eyes `pmh0_head900e` (a TGA); another mesh names head 901's
    // PLT, another a texture that is nowhere.
    let dir = scratch("worn");
    for f in [
        "pmh0_head900.plt",
        "pmh0_head901.plt",
        "pmh0_head900c.tga",
        "pmh0_head900c.mtr",
        "pmh0_head900e.tga",
    ] {
        std::fs::write(dir.join(f), b"x").unwrap();
    }
    let mut lib = Library::open(None).unwrap();
    lib.add_folder(&dir);
    let renames: std::collections::BTreeMap<String, String> =
        ["pmh0_head900c", "pmh0_head900e", "pmh0_head901", "nowhere", ""]
            .into_iter()
            .map(|from| (from.to_string(), "pmh0_head900".to_string()))
            .collect();
    let kept = mgv_stage::textures::worn_renames(lib.resman(), &renames);
    let mut kept: Vec<&str> = kept.keys().map(String::as_str).collect();
    kept.sort();
    assert_eq!(kept, ["", "nowhere", "pmh0_head901"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A dangly mesh swings in its model's own space, as the client swings
/// it: the model moving through the world swings nothing; an animation
/// moving its node does.
#[test]
fn a_dangly_mesh_swings_by_its_animation_not_by_the_world() {
    let Some(gpu) = gpu() else { return };
    let dir = scratch("swing");
    let flap = "node danglymesh flap\n  parent tri\n  diffuse 1 1 1\n  displacement 0.5\n\
  tightness 5\n  period 5\n  verts 3\n    0 0 0\n    1 0 0\n    0 1 0\n\
  faces 1\n    0 1 2 1 0 0 0 0\n  constraints 3\n    128\n    128\n    128\nendnode\n";
    let model = MOVER.replace("node dummy hook", &format!("{flap}node dummy hook"));
    std::fs::write(dir.join("mover.mdl"), model).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let mut stage = Stage::new(gpu);
    let id = stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    for _ in 0..3 {
        stage.step(&lib, 1.0 / 30.0);
    }
    assert!(!stage.actor(id).unwrap().dangly_moving(), "at rest");

    stage.actor_mut(id).unwrap().placement =
        Placement::World(Mat4::from_translation(Vec3::X * 5.0));
    stage.step(&lib, 1.0 / 30.0);
    assert!(!stage.actor(id).unwrap().dangly_moving(), "moved through the world: no swing");

    stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Loop);
    for _ in 0..3 {
        stage.step(&lib, 1.0 / 30.0);
    }
    assert!(stage.actor(id).unwrap().dangly_moving(), "moved by its animation: swings");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Keep testing partial coverage on a device that takes just one sample.
/// With multisampling the edge of the opaque panel already supplies it.
/// Otherwise give one of the panel's two triangles half opacity.
fn coverage_panel(gpu: &mg_render::Gpu) -> &'static str {
    if gpu.samples(mgv_stage::render::SAMPLES) > 1 {
        return PANEL;
    }
    "newmodel panel
setsupermodel panel NULL
classification character
beginmodelgeom panel
node dummy panel
  parent NULL
endnode
node trimesh face
  parent panel
  ambient 0 0 0
  diffuse 1 1 1
  verts 3
    -1 0 0
    1 0 0
    1 0 2
  faces 1
    0 1 2 1 0 0 0 0
endnode
node trimesh glass
  parent panel
  ambient 0 0 0
  diffuse 1 1 1
  alpha 0.5
  verts 3
    -1 0 0
    1 0 2
    -1 0 2
  faces 1
    0 1 2 1 0 0 0 0
endnode
endmodelgeom panel
donemodel panel
"
}

/// A picture behind the stage: each pixel the stage over the picture by
/// its coverage (from the stage drawn on black and on mid-gray, the
/// smoothed edges with it), the picture itself where
/// nothing covers it, tiled at its own size or stretched, the same bytes
/// twice.
#[test]
fn a_backdrop_shows_behind_the_stage() {
    use std::sync::Arc;

    use mg_image::Rgba;
    use mgv_stage::backdrop::{self, Backdrop, Fit};
    use mgv_stage::headless::{self, Shot};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("backdrop");
    std::fs::write(dir.join("panel.mdl"), coverage_panel(&gpu)).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("panel.mdl")).unwrap();
    let mut stage = Stage::new(gpu.clone());
    stage.add_model(&lib, "panel", Mat4::IDENTITY).unwrap();
    stage.settle(&lib, 0.0, 30.0);
    let mut vp = Viewport::new(&gpu);
    // A 5 by 3 picture of distinct colors (rows top first).
    let mut picture = Rgba::new(5, 3);
    for (i, p) in picture.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *p = [(i * 17) as u8, 255 - (i * 13) as u8, (i * 40 % 256) as u8, 255];
    }
    let picture = Arc::new(picture);
    let texel = |x: usize, y: usize| {
        let i = ((y % 3) * 5 + x % 5) * 4;
        [picture.data[i], picture.data[i + 1], picture.data[i + 2]]
    };
    // (From −Y, the side the panel shows, and above.)
    let shot = Shot {
        size: (64, 48),
        yaw: Some(-60.0),
        pitch: Some(35.0),
        zoom: 1.6,
        key_light: 0.3,
        ..Shot::default()
    };
    let cam = shot.camera(&stage);
    let mut take = |shot: &Shot| headless::picture(&stage, &mut vp, &lib, shot, &cam);
    let black = take(&Shot { background: Some(backdrop::ON_BLACK), ..shot.clone() });
    let white = take(&Shot { background: Some(backdrop::ON_GRAY), ..shot.clone() });
    let tiled = Shot {
        backdrop: Some(Backdrop::new("picture", picture.clone(), Fit::Tile)),
        ..shot.clone()
    };
    let over = take(&tiled);
    assert_eq!(take(&tiled), over, "the same bytes twice");
    let (mut covered, mut bare, mut between) = (0, 0, 0);
    for y in 0..48 {
        for x in 0..64 {
            let i = (y * 64 + x) * 4;
            let px = |img: &Rgba| [img.data[i], img.data[i + 1], img.data[i + 2]];
            let (b, w, got) = (px(&black), px(&white), px(&over));
            let want = backdrop::over(b, w, texel(x, y));
            let off = (0..3).map(|c| got[c].abs_diff(want[c])).max().unwrap();
            assert!(off <= 1, "({x}, {y}): {got:?}, not {want:?} (on black {b:?}, white {w:?})");
            match (b == w, w == [128; 3] && b == [0; 3]) {
                (true, _) => covered += 1,
                (_, true) => {
                    assert_eq!(got, texel(x, y), "({x}, {y}): bare, the picture's own");
                    bare += 1;
                }
                _ => between += 1,
            }
        }
    }
    assert!(covered > 50 && bare > 1000 && between > 20, "{covered} {bare} {between}");

    // Stretched: the picture's corners at the view's corners.
    let stretched =
        Shot { backdrop: Some(Backdrop::new("picture", picture.clone(), Fit::Stretch)), ..shot };
    let img = take(&stretched);
    let at = |x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        [img.data[i], img.data[i + 1], img.data[i + 2]]
    };
    assert_eq!(at(0, 0), texel(0, 0));
    assert_eq!(at(63, 0), texel(4, 0));
    assert_eq!(at(0, 47), texel(0, 2));
    assert_eq!(at(63, 47), texel(4, 2));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The ground's shadow over a backdrop: where the ground is in shadow, the
/// stage drawn on black is black and on mid-gray darker, so the picture shows
/// darkened there; the rest of the ground is unseen (the picture itself).
#[test]
fn the_ground_s_shadow_falls_on_a_backdrop() {
    use std::sync::Arc;

    use mg_image::Rgba;
    use mgv_stage::backdrop::{self, Backdrop, Fit};
    use mgv_stage::headless::{self, Shot};
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let opened = lib.open_input("plc_a01").unwrap();
    let mut stage = Stage::new(gpu.clone());
    let mut viewport = Viewport::new(&gpu);
    mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
    stage.shadow = true;
    let mut gray = Rgba::new(1, 1);
    gray.data.copy_from_slice(&[200, 200, 200, 255]);
    let shot = Shot { size: (160, 160), zoom: 1.6, ..Default::default() };
    stage.settle(&lib, shot.time, shot.fps);
    let cam = shot.camera(&stage);
    let mut take = |s: &Shot| headless::picture(&stage, &mut viewport, &lib, s, &cam);
    let black = take(&Shot { background: Some(backdrop::ON_BLACK), ..shot.clone() });
    let white = take(&Shot { background: Some(backdrop::ON_GRAY), ..shot.clone() });
    let over = take(&Shot {
        backdrop: Some(Backdrop::new("gray", Arc::new(gray), Fit::Tile)),
        ..shot.clone()
    });
    let mut shaded = 0;
    for ((b, w), o) in black
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(white.data.as_chunks::<4>().0)
        .zip(over.data.as_chunks::<4>().0)
    {
        if b[..3] == [0; 3] && (20..110).contains(&w[0]) && w[0] == w[1] && w[1] == w[2] {
            shaded += 1;
            assert!(o[0] < 200 && o[0] == o[1], "darkened gray: {o:?}");
        }
    }
    assert!(shaded > 200, "the shadow over the picture: {shaded} pixels");
}

/// A picture with transparency: each pixel the arithmetic's from the stage
/// drawn on black and on mid-gray, transparent where nothing covers it,
/// opaque where the model covers it whole, partly at the smoothed edges;
/// laid back over black it is the drawing on black; the same bytes twice.
#[test]
fn a_transparent_picture() {
    use mgv_stage::backdrop;
    use mgv_stage::headless::{self, Shot};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("transparent");
    std::fs::write(dir.join("panel.mdl"), coverage_panel(&gpu)).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("panel.mdl")).unwrap();
    let mut stage = Stage::new(gpu.clone());
    stage.add_model(&lib, "panel", Mat4::IDENTITY).unwrap();
    stage.settle(&lib, 0.0, 30.0);
    let mut vp = Viewport::new(&gpu);
    let shot = Shot {
        size: (64, 48),
        yaw: Some(-60.0),
        pitch: Some(35.0),
        zoom: 1.6,
        key_light: 0.3,
        ..Shot::default()
    };
    let cam = shot.camera(&stage);
    let mut take = |s: &Shot| headless::picture(&stage, &mut vp, &lib, s, &cam);
    let black = take(&Shot { background: Some(backdrop::ON_BLACK), ..shot.clone() });
    let gray = take(&Shot { background: Some(backdrop::ON_GRAY), ..shot.clone() });
    let cut = Shot { transparent: true, ..shot.clone() };
    let img = take(&cut);
    assert_eq!(take(&cut), img, "the same bytes twice");
    let (mut clear, mut opaque, mut partly) = (0, 0, 0);
    for (i, got) in img.data.as_chunks::<4>().0.iter().enumerate() {
        let px = |m: &mg_image::Rgba| [m.data[i * 4], m.data[i * 4 + 1], m.data[i * 4 + 2]];
        let (b, g) = (px(&black), px(&gray));
        let want = backdrop::transparent(b, g);
        let off = (0..4).map(|c| got[c].abs_diff(want[c])).max().unwrap();
        assert!(off <= 1, "{i}: {got:?}, not {want:?}");
        match got[3] {
            0 => clear += 1,
            255 => opaque += 1,
            _ => partly += 1,
        }
        // (Over black again: the drawing on black.)
        let back = (0..3).map(|c| {
            let v = f32::from(got[c]) * f32::from(got[3]) / 255.0;
            (v.round() as i32 - i32::from(b[c])).abs()
        });
        assert!(back.max().unwrap() <= 2, "{i}: over black {got:?}, drawn {b:?}");
    }
    assert!(clear > 1000 && opaque > 100 && partly > 20, "{clear} {opaque} {partly}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A campfire with transparency: its glow over nothing keeps an alpha as
/// bright as it is, and the ground's shadow is a transparent black.
#[test]
fn a_transparent_fire_keeps_its_glow_and_its_shadow() {
    use mgv_stage::headless::{self, Shot};
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let opened = lib.open_input("plc_campfr").unwrap();
    let mut stage = Stage::new(gpu.clone());
    let mut viewport = Viewport::new(&gpu);
    mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
    stage.shadow = true;
    let shot = Shot { size: (160, 160), time: 2.0, transparent: true, ..Default::default() };
    let img = headless::still(&mut stage, &mut viewport, &lib, &shot);
    let px = img.data.as_chunks::<4>().0;
    let glow = px.iter().filter(|p| p[3] > 40 && p[0] > 200 && p[2] < p[0] / 2).count();
    let shade = px.iter().filter(|p| p[..3] == [0; 3] && (20..240).contains(&p[3])).count();
    let clear = px.iter().filter(|p| p[3] == 0).count();
    assert!(glow > 100, "the flame's glow: {glow}");
    assert!(shade > 50, "the shadow, a transparent black: {shade}");
    assert!(clear > 5000, "nothing behind it: {clear}");
}

/// A skybox: a box 200 m wide about its origin, each side one color seen
/// from inside: +X red, −X green, +Y blue, −Y yellow, the top white, the
/// bottom near black (as a sky's underside is dark). The
/// colors are textures (`sky_NAME`, 1 by 1, written into `dir`), as the
/// game's skyboxes have theirs: the sky's program takes the texture alone.
fn sky_box(dir: &std::path::Path) -> String {
    type Side = (&'static str, [f32; 3], [[f32; 3]; 4]);
    let sides: [Side; 6] = [
        ("east", [1.0, 0.0, 0.0], [[1., -1., -1.], [1., 1., -1.], [1., 1., 1.], [1., -1., 1.]]),
        ("west", [0.0, 1.0, 0.0], [[-1., -1., -1.], [-1., 1., -1.], [-1., 1., 1.], [-1., -1., 1.]]),
        ("north", [0.0, 0.0, 1.0], [[-1., 1., -1.], [1., 1., -1.], [1., 1., 1.], [-1., 1., 1.]]),
        (
            "south",
            [1.0, 1.0, 0.0],
            [[-1., -1., -1.], [1., -1., -1.], [1., -1., 1.], [-1., -1., 1.]],
        ),
        ("top", [1.0, 1.0, 1.0], [[-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]]),
        (
            "bottom",
            [0.02, 0.02, 0.02],
            [[-1., -1., -1.], [1., -1., -1.], [1., 1., -1.], [-1., 1., -1.]],
        ),
    ];
    let mut s = String::from(
        "newmodel skybox\nsetsupermodel skybox NULL\nclassification effect\n\
         beginmodelgeom skybox\nnode dummy skybox\n  parent NULL\nendnode\n",
    );
    for (name, [r, g, b], verts) in sides {
        // (An uncompressed true-color TGA, one pixel, BGR.)
        let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0];
        tga.extend([b, g, r].map(|c| (c * 255.0) as u8));
        std::fs::write(dir.join(format!("sky_{name}.tga")), tga).unwrap();
        s += &format!(
            "node trimesh {name}\n  parent skybox\n  diffuse 1 1 1\n  bitmap sky_{name}\n  \
             verts 4\n"
        );
        for [x, y, z] in verts {
            s += &format!("    {} {} {}\n", x * 100.0, y * 100.0, z * 100.0);
        }
        s += "  tverts 4\n    0 0 0\n    1 0 0\n    1 1 0\n    0 1 0\n";
        s += "  faces 2\n    0 1 2 1 0 1 2 0\n    0 2 3 1 0 2 3 0\nendnode\n";
    }
    s + "endmodelgeom skybox\ndonemodel skybox\n"
}

/// A sky about the stage turns with the camera, as the area view's does:
/// from +X the camera sees the sky's −X side, from −X its +X side. It
/// stands about the eye, so coming nearer changes nothing of it; it
/// covers the background; and the stage keeps it while what is shown
/// changes.
#[test]
fn a_sky_turns_with_the_camera() {
    use mgv_stage::headless::{self, Shot};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("sky");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    std::fs::write(dir.join("skybox.mdl"), sky_box(&dir)).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    lib.add_folder(&dir);
    let mut stage = Stage::new(gpu.clone());
    stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    let mut vp = Viewport::new(&gpu);
    let shot = Shot {
        size: (48, 48),
        pitch: Some(0.0),
        sky: Some("skybox".into()),
        game_shaders: false,
        ..Shot::default()
    };
    let mut floors = Vec::new();
    // (The left edge above the horizon: the sky, beside the model; and
    // the bottom left corner: the floor below it.)
    let mut corner = |yaw: f32, zoom: f32, sky: bool| {
        let s = Shot { yaw: Some(yaw), zoom, sky: sky.then(|| "skybox".into()), ..shot.clone() };
        let img = headless::still(&mut stage, &mut vp, &lib, &s);
        let px = |row: usize| {
            let i = row * 48 * 4;
            [img.data[i], img.data[i + 1], img.data[i + 2]]
        };
        floors.push(px(47));
        px(14)
    };
    let from_east = corner(0.0, 1.0, true);
    let from_west = corner(180.0, 1.0, true);
    assert!(from_east[1] > 2 * from_east[0].max(from_east[2]), "the green side: {from_east:?}");
    assert!(from_west[0] > 2 * from_west[1].max(from_west[2]), "the red side: {from_west:?}");
    let from_north = corner(90.0, 1.0, true);
    assert!(from_north[0] > 100 && from_north[1] > 100 && from_north[2] < 60, "{from_north:?}");
    assert_eq!(corner(0.0, 3.0, true), from_east, "nearer or farther, the same sky");
    let none = corner(0.0, 1.0, false);
    let bg = stage.lighting.background.map(|c| (c * 255.0).round() as u8);
    assert!((0..3).all(|c| none[c].abs_diff(bg[c]) <= 1), "no sky: {none:?}, not {bg:?}");
    for f in floors {
        assert!((0..3).all(|c| f[c].abs_diff(bg[c]) <= 1), "the floor: {f:?}, not {bg:?}");
    }
    assert_eq!(stage.sky(), None, "a shot with none takes the sky away");
    // (A shot's own background color: the floor in it, not the sky's
    // dark underside.)
    let red = [0.5, 0.1, 0.1];
    let s = Shot { background: Some(red), yaw: Some(0.0), ..shot.clone() };
    let img = headless::still(&mut stage, &mut vp, &lib, &s);
    let i = 47 * 48 * 4;
    let want = red.map(|c| (c * 255.0).round() as u8);
    let got = [img.data[i], img.data[i + 1], img.data[i + 2]];
    assert!((0..3).all(|c| got[c].abs_diff(want[c]) <= 1), "the floor: {got:?}, not {want:?}");
    // (Kept while the stage is filled anew.)
    stage.set_sky(&lib, Some("skybox")).unwrap();
    stage.clear();
    assert_eq!(stage.sky(), Some("skybox"));
    assert!(stage.set_sky(&lib, Some("nonesuch")).is_err());
    assert_eq!(stage.sky(), Some("skybox"), "a sky that is not there leaves the one shown");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// skyboxes.2da's rows by number or label, and their times of day; a
/// model by name; row 0 is none.
#[test]
fn a_sky_box_from_skyboxes_2da() {
    use mgv_stage::sky::{Time, resolve, rows};
    let root = mg_testkit::corpus!();
    let lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let all = rows(&lib);
    assert!(all.len() >= 6 && all.iter().all(|r| r.row > 0), "{all:?}");
    assert_eq!(resolve(&lib, "1", Time::Day).unwrap(), "sky_001");
    assert_eq!(resolve(&lib, "grass_clear", Time::Night).unwrap(), "skyn_001");
    assert_eq!(resolve(&lib, "Winter_Clear", Time::Dawn).unwrap(), "wskyda_001");
    assert_eq!(resolve(&lib, "DSky_001", Time::Night).unwrap(), "dsky_001", "a model by name");
    assert!(resolve(&lib, "0", Time::Day).is_err());
    assert!(resolve(&lib, "nonesuch", Time::Day).is_err());
}

/// Under a sky the ground's shadow still falls (the Shadow switch), and
/// the floor in the background's color goes on to the sky's fade: from
/// above, the picture's corners are the background, not the sky's dark
/// underside past the ground's edge; from low, what is under the
/// horizon only darkens down to the background, with no edge in it.
#[test]
fn a_sky_keeps_the_ground_s_shadow_and_shows_no_edge() {
    use mgv_stage::headless::{self, Shot};
    let root = mg_testkit::corpus!();
    let Some(gpu) = gpu() else { return };
    let mut lib = Library::open(Some(GameInstall::new(root, None, "en"))).unwrap();
    let opened = lib.open_input("plc_a01").unwrap();
    let mut stage = Stage::new(gpu.clone());
    let mut viewport = Viewport::new(&gpu);
    mgv_stage::subject::show(&mut stage, &lib, &opened).unwrap();
    stage.shadow = true;
    let bg = stage.lighting.background.map(|c| (c * 255.0).round() as u8);
    let sky = Some("sky_001".to_string());
    let shot = Shot { size: (160, 120), pitch: Some(60.0), zoom: 1.5, sky, ..Default::default() };
    let img = headless::still(&mut stage, &mut viewport, &lib, &shot);
    let at = |img: &mg_image::Rgba, x: u32, y: u32| {
        let i = ((y * img.width + x) * 4) as usize;
        [img.data[i], img.data[i + 1], img.data[i + 2]]
    };
    for (x, y) in [(0, 0), (159, 0), (0, 119), (159, 119)] {
        let p = at(&img, x, y);
        assert!((0..3).all(|c| p[c].abs_diff(bg[c]) <= 1), "({x}, {y}): {p:?}, not {bg:?}");
    }
    let shade = img.data.as_chunks::<4>().0.iter();
    let shade = shade.filter(|p| (0..3).all(|c| p[c] + 8 < bg[c] && p[c] > 2)).count();
    assert!(shade > 300, "the shadow on the ground: {shade}");
    // (From low: down each side column, from the clouds to the bottom,
    // never lighter again, and darkening by the fade's gradient, not at
    // a floor's edge over it.)
    let low = Shot { size: (160, 160), pitch: Some(2.0), zoom: 2.0, ..shot };
    let img = headless::still(&mut stage, &mut viewport, &lib, &low);
    for x in [0, 159] {
        let sums: Vec<u32> =
            (0..160).map(|y| at(&img, x, y).iter().map(|&c| u32::from(c)).sum()).collect();
        let from = sums.iter().position(|&s| s < 330).unwrap_or(0);
        for y in from + 1..160 {
            let (s, before) = (sums[y], sums[y - 1]);
            assert!(s <= before + 3 && before <= s + 40, "column {x}, row {y}: {s} after {before}");
        }
        let last = at(&img, x, 159);
        assert!((0..3).all(|c| last[c].abs_diff(bg[c]) <= 1), "column {x}: {last:?}");
    }
}

/// A model with an emitter (particles living 2.5 s) and an effect's
/// animations: `impact` (1 s) and `duration` (2 s).
const FX: &str = "newmodel fx\nsetsupermodel fx NULL\nclassification effect\n\
beginmodelgeom fx\n\
node dummy fx\n  parent NULL\nendnode\n\
node emitter spark\n  parent fx\n  update Fountain\n  render Normal\n  blend Normal\n\
  xgrid 1\n  ygrid 1\n  lifeExp 2.5\n  birthrate 10\n  velocity 1\nendnode\n\
endmodelgeom fx\n\
newanim impact fx\n  length 1\n  transtime 0\n  node dummy fx\n    parent NULL\n  endnode\n\
doneanim impact fx\n\
newanim duration fx\n  length 2\n  transtime 0\n  node dummy fx\n    parent NULL\n  endnode\n\
doneanim duration fx\n\
donemodel fx\n";

/// `mgv animate`'s lengths: an effect's whole sequence (what plays once,
/// then once what loops, at its speed), emitters by their longest
/// particle's life, an animation as made.
#[test]
fn a_moving_picture_lasts_what_plays() {
    use mgv_stage::animate::{animation_length, effect_length, emitter_life};
    use mgv_stage::{Mode, Play, Then};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("lengths");
    std::fs::write(dir.join("fx.mdl"), FX).unwrap();
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.add_folder(&dir);
    let mut stage = Stage::new(gpu);
    let fx = stage.add_model(&lib, "fx", Mat4::IDENTITY).unwrap();
    assert_eq!(effect_length(&stage, &[fx]), 0.0, "nothing plays");
    let plays =
        || vec![Play::new("impact", Mode::Once(Then::Hold)), Play::new("duration", Mode::Loop)];
    stage.actor_mut(fx).unwrap().player.sequence(plays());
    assert_eq!(effect_length(&stage, &[fx]), 3.0, "1 s, then once the 2 s it loops");
    let a = stage.actor_mut(fx).unwrap();
    a.player.set_speed(2.0);
    a.player.sequence(plays());
    assert_eq!(effect_length(&stage, &[fx]), 1.5, "at twice the speed");
    assert_eq!(emitter_life(&stage), Some(2.5));
    assert_eq!(animation_length(&stage, fx, "duration"), Some(2.0));
    assert_eq!(animation_length(&stage, fx, "nothing"), None);
    stage.clear();
    stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
    assert_eq!(emitter_life(&stage), None, "no emitters");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A moving picture's frames, drawn one by one, are the stills of the
/// same moments, each drawn on a stage set up anew: `mgv animate`'s
/// frame `i` is `mgv render --anim A --time i/fps`.
#[test]
fn a_moving_picture_s_frames_are_its_stills() {
    use mgv_stage::headless::{self, Shot};
    let Some(gpu) = gpu() else { return };
    let dir = scratch("frames");
    std::fs::write(dir.join("mover.mdl"), MOVER).unwrap();
    let mut lib = Library::open(None).unwrap();
    lib.open_file(&dir.join("mover.mdl")).unwrap();
    let staged = || {
        let mut stage = Stage::new(gpu.clone());
        let id = stage.add_model(&lib, "mover", Mat4::IDENTITY).unwrap();
        stage.actor_mut(id).unwrap().player.play(Some("rise"), PlayMode::Loop);
        stage
    };
    let shot = Shot { size: (48, 48), fps: 4.0, game_shaders: false, ..Shot::default() };
    let mut vp = Viewport::new(&gpu);
    let cam =
        shot.camera_on(0.0, &mgv_stage::animate::corners(Vec3::splat(-1.0), Vec3::splat(2.0)));
    let mut frames = Vec::new();
    let mut stage = staged();
    let count = mgv_stage::animate::frame_count(&shot, 1.0);
    assert_eq!(count, 4);
    mgv_stage::animate::clip_each(&mut stage, &mut vp, &lib, &shot, count, &cam, |f| {
        frames.push(f);
        Ok::<_, ()>(())
    })
    .unwrap();
    for (i, f) in frames.iter().enumerate() {
        let mut fresh = staged();
        let at = Shot { time: i as f32 / 4.0, ..shot.clone() };
        headless::ready(&mut fresh, &lib, &at);
        let still = headless::picture(&fresh, &mut vp, &lib, &at, &cam);
        assert!(still.data == f.data, "frame {i}");
    }
    assert!(frames[0].data != frames[2].data, "it moves");
    std::fs::remove_dir_all(&dir).unwrap();
}
