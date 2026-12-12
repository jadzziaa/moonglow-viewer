//! A whole area as one picture: its tiles, and its placed objects if
//! asked, drawn as Moonglow Toolset's area view draws them (mg-area's
//! scene: the tileset's models at each tile's place, turn and height, the
//! area's sun, moon and tile lights, the tiles' emitters).

use std::collections::HashMap;

use glam::Vec3;
use mg_area::{AreaModel, AreaScene, ObjectKind, TILE_SIZE, View};
use mg_gff::Struct;
use mg_image::Rgba;
use mg_rules::GameData;

use crate::Viewport;
use crate::camera::OrbitCamera;
use crate::headless::Shot;

/// How high above a tile's floor the framing reaches, metres: about a
/// storey's walls, so a pitched view keeps them in the picture.
pub const WALL_HEIGHT: f32 = 5.0;

/// What [`area_picture`] draws, beyond the shot's camera, size and light.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaShot {
    /// The camera (`yaw`, `pitch`, `zoom`), size, time, background, key
    /// light and shaders. Its view is the area seen from above, north up,
    /// unless its yaw and pitch say otherwise.
    pub shot: Shot,
    /// The placed creatures, doors, placeables and items are drawn (never
    /// the markers of waypoints, triggers, encounters, sounds and stores).
    pub objects: bool,
    /// The tiles' parts that fade in the game to show what is under them
    /// (roofs, vaults, upper walls, timbers: `tilefade` 1) are left out, as
    /// Aurora's Fade Geometry leaves them out.
    pub fade: bool,
    /// Night (`Some(true)`) or day; `None`: what the area shows first.
    pub night: Option<bool>,
    /// The area's fog.
    pub fog: bool,
    /// Lit by an even working light in place of the area's own, as the
    /// toolset's area view with its lighting off (Aurora's lighting
    /// switched off): a dark interior shows.
    pub even_light: bool,
    /// Brightness in stops: the picture's light times 2 to this power (0:
    /// as drawn, true to the game).
    pub exposure: f32,
    /// A map picture (the module map's prototype): this many pixels a
    /// tile, straight down, north up, the picture exactly the area's
    /// grid (`Width` × `Height` tiles), so that a point of the area is a
    /// known pixel. The shot's size, yaw, pitch and zoom do not count.
    pub map_scale: Option<u32>,
}

impl Default for AreaShot {
    fn default() -> AreaShot {
        AreaShot {
            shot: Shot::default(),
            objects: false,
            fade: true,
            night: None,
            fog: false,
            even_light: false,
            exposure: 0.0,
            map_scale: None,
        }
    }
}

/// [`area_picture`]'s picture and what went into it.
#[derive(Debug)]
pub struct AreaPicture {
    pub picture: Rgba,
    /// Tiles in the area, and those whose model did not load (drawn as
    /// nothing).
    pub tiles: usize,
    pub failed_tiles: usize,
    /// Placed objects drawn.
    pub objects: usize,
}

/// The area of `are` and `git` as the toolset reads it, with its tileset
/// from the game's load order (an error for a tileset that is not there
/// or cannot be read: there would be no tiles to draw).
pub fn area_model(game: &GameData, are: &Struct, git: &Struct) -> Result<AreaModel, String> {
    let name = are.resref("Tileset").ok_or("the area names no tileset")?;
    let tileset = mg_area::tileset(game, name).map_err(|e| e.to_string())?;
    Ok(AreaModel::read(game, are, git, Some(&tileset)))
}

/// The area view's settings for a shot: lit by the area's light, its
/// skybox and the tile border left out (the background's color around
/// the area), the objects shown as asked.
pub fn view(area: &AreaModel, a: &AreaShot) -> View {
    let mut view = View {
        time: a.shot.time,
        night: a.night.unwrap_or_else(|| area.lighting.night_by_default()),
        fog: a.fog,
        fade: a.fade,
        lit: !a.even_light,
        sky: false,
        border: false,
        ..View::of(area)
    };
    for kind in ObjectKind::ALL {
        let drawn = matches!(
            kind,
            ObjectKind::Creature | ObjectKind::Door | ObjectKind::Placeable | ObjectKind::Item
        );
        view.show[kind.index()] = a.objects && drawn;
    }
    view
}

/// The points the camera frames: each tile's corners at its floor and
/// [`WALL_HEIGHT`] above it (the tiles alone, so that the objects drawn
/// or not keep one camera).
pub fn frame_points(area: &AreaModel) -> Vec<Vec3> {
    let half = TILE_SIZE / 2.0;
    let mut points = Vec::new();
    for t in &area.tiles {
        for (dx, dy) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
            for up in [0.0, WALL_HEIGHT] {
                points.push(t.position + Vec3::new(dx, dy, up));
            }
        }
    }
    points
}

/// The points the camera frames when the tiles draw something: the
/// corners of each mesh's bounds as its tile places it, so empty tiles
/// and the margins of the grid are left out of the picture. The scene is
/// the tiles' alone, so that the objects drawn or not keep one camera.
pub fn drawn_points(scene: &mg_render::Scene) -> Vec<Vec3> {
    let mut points = Vec::new();
    for i in &scene.instances {
        for m in &i.model.meshes {
            let node = i.model.rest.get(m.node).copied().unwrap_or(glam::Mat4::IDENTITY);
            let world = i.transform * node;
            for c in 0..8 {
                let pick = |bit: usize, lo: f32, hi: f32| if c & bit == 0 { lo } else { hi };
                let local = Vec3::new(
                    pick(1, m.min.x, m.max.x),
                    pick(2, m.min.y, m.max.y),
                    pick(4, m.min.z, m.max.z),
                );
                let p = world.transform_point3(local);
                if p.is_finite() {
                    points.push(p);
                }
            }
        }
    }
    points
}

/// The side of the pictures the camera is fitted on, pixels.
const FIT_SIDE: u32 = 320;
/// How many times the camera is fitted to what it shows (twice: the
/// second takes in what the perspective of the first moved).
const FIT_PASSES: usize = 2;
/// How much of the picture what is shown fills, across its longer side.
pub const FILL: f32 = 0.94;

/// The box of a picture's pixels that differ from the background by more
/// than a little, in normalized device coordinates (x right and y up,
/// -1 to 1): `(x0, y0, x1, y1)`; `None` where nothing differs.
pub fn shown_box(picture: &Rgba, background: [u8; 3]) -> Option<(f32, f32, f32, f32)> {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (i, p) in picture.data.as_chunks::<4>().0.iter().enumerate() {
        if (0..3).any(|c| p[c].abs_diff(background[c]) > 3) {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    (x0 < x1).then(|| {
        let nx = |x: usize| x as f32 / w as f32 * 2.0 - 1.0;
        let ny = |y: usize| 1.0 - y as f32 / h as f32 * 2.0;
        (nx(x0), ny(y1), nx(x1), ny(y0))
    })
}

/// The camera moved across the view and nearer or farther so that what
/// fills `shown` (a box in its picture, as [`shown_box`] gives) is in
/// the middle and fills [`FILL`] of the picture, its angle kept.
pub fn reframed(cam: OrbitCamera, aspect: f32, shown: (f32, f32, f32, f32)) -> OrbitCamera {
    let (x0, y0, x1, y1) = shown;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let extent = ((x1 - x0) / 2.0).max((y1 - y0) / 2.0) / FILL;
    let (yaw, pitch) = (cam.yaw, cam.pitch);
    let dir = Vec3::new(pitch.cos() * yaw.cos(), pitch.cos() * yaw.sin(), pitch.sin());
    let right = Vec3::Z.cross(dir).normalize_or_zero();
    let up = dir.cross(right);
    let half_h = cam.distance * (cam.fov_y / 2.0).tan();
    let half_w = half_h * aspect;
    OrbitCamera {
        target: cam.target + right * cx * half_w + up * cy * half_h,
        distance: cam.distance * extent.clamp(0.05, 4.0),
        ..cam
    }
}

/// Brightens (or darkens) a picture by `stops`: each color's light, in
/// linear terms, times 2 to that power, kept to white; alpha as it is.
pub fn exposed(picture: &mut Rgba, stops: f32) {
    if stops == 0.0 || !stops.is_finite() {
        return;
    }
    let gain = 2f32.powf(stops);
    let table: Vec<u8> = (0..=255u8)
        .map(|v| {
            let c = f32::from(v) / 255.0;
            let lin = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            let l = (lin * gain).min(1.0);
            let s = if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
            (s * 255.0).round() as u8
        })
        .collect();
    for p in picture.data.as_chunks_mut::<4>().0 {
        for c in &mut p[..3] {
            *c = table[usize::from(*c)];
        }
    }
}

/// The camera of a shot over the area: from above (north up) unless the
/// shot's yaw and pitch turn it, as close as shows every point.
pub fn area_camera(shot: &Shot, points: &[Vec3]) -> OrbitCamera {
    let shot = Shot {
        yaw: Some(shot.yaw.unwrap_or(-90.0)),
        pitch: Some(shot.pitch.unwrap_or(90.0)),
        ..shot.clone()
    };
    shot.camera_on(crate::subject::FACING_Y, points)
}

/// Draws the area of `are` and `git` (read with `game`'s load order) as
/// one picture.
pub fn area_picture(
    gpu: &mg_render::Gpu,
    viewport: &mut Viewport,
    game: &GameData,
    are: &Struct,
    git: &Struct,
    a: &AreaShot,
) -> Result<AreaPicture, String> {
    let area = area_model(game, are, git)?;
    let scene = AreaScene::new(gpu, game, &area);
    let view = view(&area, a);
    let tiles_only = View { show: [false; 9], ..view };
    let mut points = drawn_points(&scene.scene(&area, &tiles_only));
    if points.is_empty() {
        points = frame_points(&area);
    }
    if let Some(px) = a.map_scale {
        return Ok(map_picture(gpu, viewport, game, &area, &scene, &view, a, px));
    }
    let mut cam = area_camera(&Shot { zoom: 1.0, ..a.shot.clone() }, &points);
    // (Fitted again to what the tiles show: a tile drawn black, as the
    // margins of interiors are, is no part of the picture.)
    let (w, h) = a.shot.size;
    let small = ((w * FIT_SIDE / w.max(h)).max(8), (h * FIT_SIDE / w.max(h)).max(8));
    let aspect = w as f32 / h as f32;
    let mut tiles = scene.scene(&area, &tiles_only);
    if let Some(bg) = a.shot.background {
        tiles.background = bg;
    }
    let bg = tiles.background.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let renderer = viewport.renderer();
    renderer.game_shaders = a.shot.game_shaders;
    renderer.game_background = false;
    for _ in 0..FIT_PASSES {
        let targets = viewport.draw(gpu, &game.resman, &tiles, &cam.camera(), small);
        let seen = gpu.read_rgba(&targets.color);
        let Some(shown) = shown_box(&seen, bg) else { break };
        cam = reframed(cam, aspect, shown);
    }
    cam.distance *= a.shot.zoom.max(0.01);
    let camera = cam.camera();
    let mut drawn = scene.scene(&area, &view);
    // (The tiles' emitters, torches' flames and hearths' smoke, as the
    // area view draws them from its first frame: run ahead as they are
    // new.)
    let mut sims = HashMap::new();
    drawn.particles = scene.particles(&area, &view, &mut sims, 0.0, camera.view());
    drawn.lights.extend(a.shot.key_light(&cam));
    if let Some(bg) = a.shot.background {
        drawn.background = bg;
    }
    let renderer = viewport.renderer();
    renderer.game_shaders = a.shot.game_shaders;
    renderer.game_background = false;
    let targets = viewport.draw(gpu, &game.resman, &drawn, &camera, a.shot.size);
    let mut picture = gpu.read_rgba(&targets.color);
    exposed(&mut picture, a.exposure);
    Ok(AreaPicture {
        picture,
        tiles: area.tiles.len(),
        failed_tiles: scene.failed_tiles(&area, &[]).len(),
        objects: area.objects.iter().filter(|o| view.shows(o.kind)).count(),
    })
}

/// The field of view of a map picture's camera: the renderer has no
/// orthographic camera, so the map is taken from far away through a
/// narrow lens (a wall 10 m high at the edge of a 32-tile area leans by
/// under a twentieth of a meter).
const MAP_FOV: f32 = 0.004;
/// A map picture's camera leans this far from straight down, where the
/// view's up vector would be undefined.
const MAP_PITCH: f32 = std::f32::consts::FRAC_PI_2 - 0.0005;

/// The camera of a map picture over an area `width` by `height` tiles:
/// its grid fills the picture, north up.
pub fn map_camera(width: u32, height: u32) -> mg_render::Camera {
    let (w, h) = (width.max(1) as f32 * TILE_SIZE, height.max(1) as f32 * TILE_SIZE);
    let target = Vec3::new(w / 2.0, h / 2.0, 0.0);
    let distance = h / 2.0 / (MAP_FOV / 2.0).tan();
    let dir = Vec3::new(0.0, -MAP_PITCH.cos(), MAP_PITCH.sin());
    mg_render::Camera {
        eye: target + dir * distance,
        target,
        fov_y: MAP_FOV,
        near: distance - 200.0,
        far: distance + 200.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn map_picture(
    gpu: &mg_render::Gpu,
    viewport: &mut Viewport,
    game: &GameData,
    area: &AreaModel,
    scene: &AreaScene,
    view: &View,
    a: &AreaShot,
    px: u32,
) -> AreaPicture {
    let size = (area.width.max(1) * px, area.height.max(1) * px);
    let camera = map_camera(area.width, area.height);
    let mut drawn = scene.scene(area, view);
    let mut sims = HashMap::new();
    drawn.particles = scene.particles(area, view, &mut sims, 0.0, camera.view());
    if let Some(bg) = a.shot.background {
        drawn.background = bg;
    }
    let renderer = viewport.renderer();
    renderer.game_shaders = a.shot.game_shaders;
    renderer.game_background = false;
    let targets = viewport.draw(gpu, &game.resman, &drawn, &camera, size);
    let mut picture = gpu.read_rgba(&targets.color);
    exposed(&mut picture, a.exposure);
    AreaPicture {
        picture,
        tiles: area.tiles.len(),
        failed_tiles: scene.failed_tiles(area, &[]).len(),
        objects: area.objects.iter().filter(|o| view.shows(o.kind)).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera of an area two tiles across and three up looks straight
    /// down with north at the top, every corner in the picture, and keeps
    /// to the area when the picture is wide.
    #[test]
    fn an_area_is_framed_from_above_north_up() {
        let corners: Vec<Vec3> = [(0.0, 0.0), (20.0, 0.0), (0.0, 30.0), (20.0, 30.0)]
            .into_iter()
            .flat_map(|(x, y)| [Vec3::new(x, y, 0.0), Vec3::new(x, y, WALL_HEIGHT)])
            .collect();
        for size in [(512, 512), (1024, 256)] {
            let shot = Shot { size, ..Shot::default() };
            let camera = area_camera(&shot, &corners).camera();
            let aspect = size.0 as f32 / size.1 as f32;
            let clip = camera.projection(aspect) * camera.view();
            let seen = |p: Vec3| {
                let c = clip * p.extend(1.0);
                c.truncate().truncate() / c.w
            };
            for &p in &corners {
                let s = seen(p);
                assert!(s.x.abs() <= 1.0 && s.y.abs() <= 1.0, "{p} at {s} in {size:?}");
            }
            let (south, north) =
                (seen(Vec3::new(10.0, 0.0, 0.0)), seen(Vec3::new(10.0, 30.0, 0.0)));
            assert!(north.y > south.y, "north up");
            let (west, east) = (seen(Vec3::new(0.0, 15.0, 0.0)), seen(Vec3::new(20.0, 15.0, 0.0)));
            assert!(east.x > west.x, "east right");
        }
    }

    /// A map picture's camera puts the corners of the area's grid at the
    /// corners of the picture, north up, and a wall's top within a
    /// hundredth of a tile of its foot.
    #[test]
    fn a_map_camera_puts_the_grid_on_the_picture() {
        let camera = map_camera(2, 3);
        let clip = camera.projection(2.0 / 3.0) * camera.view();
        let seen = |x: f32, y: f32, z: f32| {
            let c = clip * Vec3::new(x, y, z).extend(1.0);
            assert!(c.z / c.w > 0.0 && c.z / c.w < 1.0, "in the depth range");
            c.truncate().truncate() / c.w
        };
        for (p, want) in [
            ((0.0, 0.0), (-1.0, -1.0)),
            ((20.0, 0.0), (1.0, -1.0)),
            ((0.0, 30.0), (-1.0, 1.0)),
            ((20.0, 30.0), (1.0, 1.0)),
        ] {
            let s = seen(p.0, p.1, 0.0);
            assert!((s.x - want.0).abs() < 2e-3 && (s.y - want.1).abs() < 2e-3, "{p:?} at {s}");
            let top = seen(p.0, p.1, 10.0);
            // (A hundredth of a tile: 0.1 m of 20 m across is 0.01 in device units.)
            assert!((top - s).length() < 0.01, "a wall at {p:?} leans by {}", (top - s).length());
        }
    }

    /// The box of what differs from the background, in device
    /// coordinates (y up); none in a picture of the background alone.
    #[test]
    fn the_shown_box_is_what_differs_from_the_background() {
        let mut p = Rgba::new(10, 10);
        for px in p.data.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[20, 20, 20, 255]);
        }
        assert_eq!(shown_box(&p, [20, 20, 20]), None);
        // Pixels (2, 1) and (6, 4): columns 2 to 7, rows 1 to 5.
        for (x, y) in [(2, 1), (6, 4)] {
            p.data[(y * 10 + x) * 4..][..3].copy_from_slice(&[40, 20, 20]);
        }
        let b = shown_box(&p, [20, 20, 20]).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(b.0, -0.6) && near(b.2, 0.4), "{b:?}");
        assert!(near(b.1, 0.0) && near(b.3, 0.8), "y up: {b:?}");
        // (A difference of 3 or less is the background's.)
        p.data[0] = 23;
        assert_eq!(shown_box(&p, [20, 20, 20]), Some(b));
    }

    /// Points that fill the middle of a pitched picture loosely and off
    /// its center fill it, centered, after the camera is reframed on them.
    #[test]
    fn a_pitched_view_is_reframed_on_what_it_shows() {
        let room: Vec<Vec3> = [(12.0, 10.0), (28.0, 10.0), (12.0, 30.0), (28.0, 30.0)]
            .into_iter()
            .flat_map(|(x, y)| [Vec3::new(x, y, 0.0), Vec3::new(x, y, 3.0)])
            .collect();
        let grid: Vec<Vec3> = [(0.0, 0.0), (40.0, 0.0), (0.0, 40.0), (40.0, 40.0)]
            .map(|(x, y)| Vec3::new(x, y, 0.0))
            .to_vec();
        let size = (800, 600);
        let aspect = 800.0 / 600.0;
        let shot = Shot { size, yaw: Some(-60.0), pitch: Some(55.0), ..Shot::default() };
        let boxed = |cam: &OrbitCamera| {
            let c = cam.camera();
            let clip = c.projection(aspect) * c.view();
            room.iter().fold((9f32, 9f32, -9f32, -9f32), |b, p| {
                let q = clip * p.extend(1.0);
                let (x, y) = (q.x / q.w, q.y / q.w);
                (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
            })
        };
        let mut cam = area_camera(&shot, &grid);
        let before = boxed(&cam);
        for _ in 0..FIT_PASSES {
            cam = reframed(cam, aspect, boxed(&cam));
        }
        let after = boxed(&cam);
        let fill = |b: (f32, f32, f32, f32)| ((b.2 - b.0) / 2.0).max((b.3 - b.1) / 2.0);
        assert!(fill(before) < 0.8, "loose at first: {before:?}");
        assert!((fill(after) - FILL).abs() < 0.03, "{after:?}");
        assert!(((after.0 + after.2) / 2.0).abs() < 0.03, "centered across: {after:?}");
        assert!(((after.1 + after.3) / 2.0).abs() < 0.03, "centered up and down: {after:?}");
        assert_eq!(
            (cam.yaw, cam.pitch),
            (-60f32.to_radians(), 55f32.to_radians()),
            "its angle kept"
        );
    }

    /// One stop doubles each color's light (in linear terms) and minus one
    /// halves it; white stays white, black black, alpha as it was, and 0
    /// changes nothing.
    #[test]
    fn exposure_is_in_stops_of_linear_light() {
        let mut p = Rgba::new(4, 1);
        p.data = vec![0, 0, 0, 7, 255, 255, 255, 200, 128, 128, 128, 255, 188, 188, 188, 255];
        let kept = p.data.clone();
        exposed(&mut p, 0.0);
        assert_eq!(p.data, kept);
        let mut up = p.clone();
        exposed(&mut up, 1.0);
        // 128 is 0.216 in linear light; twice that, 0.432, is 176.
        assert_eq!(&up.data[..12], &[0, 0, 0, 7, 255, 255, 255, 200, 176, 176, 176, 255]);
        assert_eq!(up.data[12], 255, "kept to white");
        let mut down = p.clone();
        exposed(&mut down, -1.0);
        // 188 is 0.503 in linear light; half of that, 0.251, is 137.
        assert_eq!(down.data[12], 137);
    }
}
