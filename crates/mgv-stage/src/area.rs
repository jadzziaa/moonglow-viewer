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
}

impl Default for AreaShot {
    fn default() -> AreaShot {
        AreaShot { shot: Shot::default(), objects: false, fade: true, night: None, fog: false }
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
    let cam = area_camera(&a.shot, &frame_points(&area));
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
    let picture = gpu.read_rgba(&targets.color);
    Ok(AreaPicture {
        picture,
        tiles: area.tiles.len(),
        failed_tiles: scene.failed_tiles(&area, &[]).len(),
        objects: area.objects.iter().filter(|o| view.shows(o.kind)).count(),
    })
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
}
