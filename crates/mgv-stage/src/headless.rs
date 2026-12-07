//! Rendering without a window: stills and turntables, stepped at fixed
//! intervals so the same request gives the same image.

use glam::Vec3;
use mg_image::Rgba;
use mg_render::PointLight;
use mgv_library::Library;

use crate::camera::{OrbitCamera, View};
use crate::{Stage, Viewport};

/// How to take a picture of the stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// Width and height in pixels.
    pub size: (u32, u32),
    /// Seconds of animation (and particles) before the picture.
    pub time: f32,
    /// Steps per second while getting there.
    pub fps: f32,
    pub view: View,
    /// Overrides the view's angles (degrees; the yaw around Z from +X,
    /// whichever way the model faces).
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    /// Distance as a multiple of the framed distance (1: the bounds fill
    /// the picture).
    pub zoom: f32,
    pub background: Option<[f32; 3]>,
    /// A picture behind the stage in place of the background color
    /// ([`crate::backdrop`]).
    pub backdrop: Option<crate::Backdrop>,
    /// A picture with transparency: nothing under the model, which covers
    /// what it draws over by its coverage (smoothed edges, see-through
    /// parts and the ground's shadow partly), the ground itself unseen
    /// ([`crate::backdrop::transparent`]). It goes before a backdrop.
    pub transparent: bool,
    /// A skybox about the stage, by its model's name ([`crate::sky`]):
    /// it covers the background, so it goes before transparency and a
    /// backdrop.
    pub sky: Option<String>,
    /// A light at the camera, so the sides in view are lit whatever the
    /// sun's direction (a mesh with no ambient colour is black out of the
    /// sun): its linear strength, 0 (none) to 1. About 0.3 is as strong as
    /// the studio sun. It reaches `KEY_LIGHT_REACH` times the camera's
    /// distance, so it falls off little across the model.
    pub key_light: f32,
    /// PLT colours (by layer: `textures::PLT_LAYERS`) for what has none of
    /// its own: a body part or an animation base on its own, which a
    /// creature or an item would colour. Creatures and blueprints keep
    /// theirs.
    pub plt_colors: Option<[u8; 10]>,
    /// The models' shadow casters in blue in place of their visible meshes
    /// ([`Stage::casters`]).
    pub casters: bool,
    /// Drawn with the game's own shaders where they compile (else with
    /// Moonglow's): [`crate::GAME_SHADERS_BY_DEFAULT`].
    pub game_shaders: bool,
}

/// How far the key light reaches, as a multiple of the camera's distance.
pub const KEY_LIGHT_REACH: f32 = 10.0;

impl Default for Shot {
    fn default() -> Shot {
        Shot {
            size: (512, 512),
            time: 0.0,
            fps: 30.0,
            view: View::ThreeQuarter,
            yaw: None,
            pitch: None,
            zoom: 1.0,
            background: None,
            backdrop: None,
            transparent: false,
            sky: None,
            key_light: 0.0,
            plt_colors: None,
            casters: false,
            game_shaders: crate::GAME_SHADERS_BY_DEFAULT,
        }
    }
}

impl Shot {
    /// The camera for the stage's current bounds, as close as shows all of
    /// them from its angle.
    pub fn camera(&self, stage: &Stage) -> OrbitCamera {
        self.camera_fit(stage, true)
    }

    /// The camera for a turn around the stage: far enough for every side.
    pub fn camera_turning(&self, stage: &Stage) -> OrbitCamera {
        self.camera_fit(stage, false)
    }

    /// The camera for points (a clip's, gathered over its frames), as
    /// close as shows all of them from its angle; `front`: which way what
    /// is shown faces ([`Stage::front`]).
    pub fn camera_on(&self, front: f32, points: &[Vec3]) -> OrbitCamera {
        let mut cam = self.angled(front);
        if points.is_empty() {
            cam.frame(Vec3::splat(-1.0), Vec3::splat(1.0));
        } else {
            cam.frame_tight(points, self.size.0 as f32 / self.size.1.max(1) as f32);
        }
        cam.distance *= self.zoom.max(0.01);
        cam
    }

    /// A camera at the shot's angle, not yet framed.
    fn angled(&self, front: f32) -> OrbitCamera {
        let mut cam = OrbitCamera { front, ..OrbitCamera::default() };
        cam.set_view(self.view);
        if let Some(y) = self.yaw {
            cam.yaw = y.to_radians();
        }
        if let Some(p) = self.pitch {
            cam.pitch = p.to_radians().clamp(-1.55, 1.55);
        }
        cam
    }

    fn camera_fit(&self, stage: &Stage, tight: bool) -> OrbitCamera {
        let mut cam = self.angled(stage.front);
        let points = stage.shown_points();
        if tight && !points.is_empty() {
            cam.frame_tight(&points, self.size.0 as f32 / self.size.1.max(1) as f32);
        } else {
            let (min, max) =
                stage.bounds_with_particles().unwrap_or((Vec3::splat(-1.0), Vec3::splat(1.0)));
            cam.frame(min, max);
        }
        cam.distance *= self.zoom.max(0.01);
        cam
    }

    /// The key light for a camera, when the shot has one: white, at the
    /// camera, the highest priority (kept however many lights the models
    /// bring).
    pub fn key_light(&self, cam: &OrbitCamera) -> Option<PointLight> {
        (self.key_light > 0.0).then(|| PointLight {
            position: cam.camera().eye,
            color: Vec3::splat(self.key_light.min(1.0)),
            cutoff: cam.distance * KEY_LIGHT_REACH,
            ambient_only: false,
            priority: 1,
            // (A studio light: no creature's shadow is cast from it.)
            casts_shadows: false,
            object: None,
            shadow_lift: 0.0,
            shadow_radius: 0.0,
        })
    }
}

/// Readies the stage for a shot: its casters, background color and sky
/// as the shot asks (the ground and a sky's floor are made in the
/// background's color as it steps), stepped to the shot's time from the
/// start.
pub fn ready(stage: &mut Stage, lib: &Library, shot: &Shot) {
    stage.casters = shot.casters;
    if let Some(bg) = shot.background {
        stage.lighting.background = bg;
    }
    // (A sky the shot names that does not load leaves none: the command
    // line checked it in making the shot.)
    if stage.set_sky(lib, shot.sky.as_deref()).is_err() {
        let _ = stage.set_sky(lib, None);
    }
    stage.settle(lib, shot.time, shot.fps);
}

/// Steps the stage to the shot's time (from the start) and renders it.
pub fn still(stage: &mut Stage, viewport: &mut Viewport, lib: &Library, shot: &Shot) -> Rgba {
    ready(stage, lib, shot);
    picture(stage, viewport, lib, shot, &shot.camera(stage))
}

/// The shot of a gallery's pictures, `side` pixels square: the command
/// line's (`mgv gallery`, `mgv render`) as its options are by default, at
/// that size, so that the window's pictures are framed and lit as its
/// galleries are.
pub fn thumbnail_shot(side: u32) -> Shot {
    Shot { size: (side, side), ..Shot::default() }
}

/// [`still`] for a window that keeps going: the game's programs are made
/// while the frames go on, not waited for. `None` (nothing read back)
/// while a program the picture needs is still being made (its meshes drawn
/// with Moonglow's own shader) or a texture read, unless `as_drawn`: then
/// the picture as it is. Once nothing waits it is [`still`]'s picture.
pub fn still_unwaited(
    stage: &mut Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    as_drawn: bool,
) -> Option<Rgba> {
    ready(stage, lib, shot);
    let cam = shot.camera(stage);
    draw(stage, viewport, lib, shot, &cam, false);
    let d = viewport.drawn();
    let whole = d.game_pending == 0 && d.textures_pending == 0;
    (whole || as_drawn).then(|| read_back(stage, viewport))
}

/// Renders the stage as it is, from a camera.
pub fn picture(
    stage: &Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    cam: &OrbitCamera,
) -> Rgba {
    draw(stage, viewport, lib, shot, cam, true);
    read_back(stage, viewport)
}

/// The viewport's last frame, read back (rows top first).
fn read_back(stage: &Stage, viewport: &Viewport) -> Rgba {
    let (color, _) = viewport.shown().expect("drawn before it is read");
    stage.gpu().read_rgba(color)
}

/// Draws [`picture`]'s frame into the viewport's targets; `wait`: the
/// frame waits for the game's programs (else they are made in the
/// background, Moonglow's shader drawing meanwhile).
fn draw(
    stage: &Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    cam: &OrbitCamera,
    wait: bool,
) {
    let camera = stage.camera(cam);
    let on = |background: [f32; 3]| {
        let mut scene = stage.scene_on(camera.view(), background);
        scene.lights.extend(shot.key_light(cam));
        if shot.plt_colors.is_some() {
            for i in scene.instances.iter_mut().filter(|i| i.plt_colors.is_none()) {
                i.plt_colors = shot.plt_colors;
            }
        }
        scene
    };
    // (A picture drawn once: the frame waits for the game's programs,
    // unless the caller draws it again.)
    let renderer = viewport.renderer();
    renderer.game_shaders = shot.game_shaders;
    renderer.game_background = !wait;
    use crate::backdrop::Under;
    let under = match &shot.backdrop {
        _ if stage.sky().is_some() => None,
        _ if shot.transparent => Some(Under::Nothing),
        Some(b) => Some(Under::Picture(b)),
        None => None,
    };
    match under {
        Some(u) => viewport.draw_over(stage.gpu(), lib.resman(), &on, &camera, shot.size, u, None),
        None => {
            let scene = on(shot.background.unwrap_or(stage.lighting.background));
            viewport.draw(stage.gpu(), lib.resman(), &scene, &camera, shot.size);
        }
    }
}

/// `frames` pictures turning once around the stage, the animation running
/// at `fps` between them (after the shot's time). The camera is framed
/// once, on the bounds at the start, so the model does not jump.
pub fn turntable(
    stage: &mut Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    frames: usize,
) -> Vec<Rgba> {
    ready(stage, lib, shot);
    let mut cam = shot.camera_turning(stage);
    let start = cam.yaw;
    let frames = frames.max(1);
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        cam.yaw = start + std::f32::consts::TAU * i as f32 / frames as f32;
        out.push(picture(stage, viewport, lib, shot, &cam));
        stage.step(lib, 1.0 / shot.fps.max(1.0));
    }
    out
}

/// How much a particle must show to count in a clip's framing (its alpha,
/// and an added one's colour too: black adds nothing): fading ones drift
/// far and would leave the clip small.
pub const SEEN_ALPHA: f32 = 0.05;

/// Where what is drawn is, for a clip's framing: the meshes' vertices, and
/// each particle that shows ([`SEEN_ALPHA`]) by its quad shrunk to half
/// about its middle: a particle's texture fades towards its edges (a
/// fireball's smoke reaches 4 m at its corners, its cloud far less).
fn seen_points(stage: &Stage) -> Vec<Vec3> {
    use mg_render::particles::ParticleBlend;
    let mut out: Vec<Vec3> = stage
        .posed(false)
        .into_iter()
        .flat_map(|m| m.positions)
        .filter(|p| p.is_finite())
        .collect();
    let scene = stage.scene(glam::Mat4::IDENTITY);
    for b in &scene.particles {
        let seen = |c: [f32; 4]| match b.blend {
            ParticleBlend::Lighten => c[3] * c[0].max(c[1]).max(c[2]),
            _ => c[3],
        };
        // (Six corners a particle: two triangles.)
        for quad in b.vertices.chunks(6) {
            if !quad.iter().any(|v| seen(v.color) >= SEEN_ALPHA) {
                continue;
            }
            let mid = quad.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / quad.len() as f32;
            out.extend(
                quad.iter()
                    .map(|v| mid + (Vec3::from(v.pos) - mid) * 0.5)
                    .filter(|p| p.is_finite()),
            );
        }
    }
    out
}

/// What a clip's one camera is framed on ([`clip_points`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// Everything shown over the whole clip: the model, its effects'
    /// models and their particles, wherever they go.
    Clip,
    /// The model alone (its meshes over the whole clip), the effects
    /// framed or not as they fall.
    Model,
}

/// The first pass of a clip: steps the stage through the clip's `frames`
/// (from the shot's time, at its fps) and gathers where everything the
/// framing takes is in any of them; `effects`: the effects' actors, which
/// [`Framing::Model`] leaves out. The stage is used up: the frames are
/// drawn from a stage set up again the same way ([`clip`]), so that the
/// camera, fitted to all of them, never moves.
pub fn clip_points(
    stage: &mut Stage,
    lib: &Library,
    shot: &Shot,
    frames: usize,
    framing: Framing,
    effects: &[crate::ActorId],
) -> Vec<Vec3> {
    ready(stage, lib, shot);
    let mut points = Vec::new();
    for i in 0..frames.max(1) {
        if i > 0 {
            stage.step(lib, 1.0 / shot.fps.max(1.0));
        }
        match framing {
            Framing::Clip => points.extend(seen_points(stage)),
            Framing::Model => points.extend(
                stage
                    .posed(false)
                    .into_iter()
                    .filter(|m| {
                        !matches!(m.owner, crate::posed::Owner::Actor(a) if effects.contains(&a))
                    })
                    .flat_map(|m| m.positions)
                    .filter(|p| p.is_finite()),
            ),
        }
    }
    points
}

/// A clip's `frames` pictures from one camera, the stage stepping at the
/// shot's fps from its time between them: frame `i` is the stage at
/// `time + i / fps`, as [`still`] would draw it then.
pub fn clip(
    stage: &mut Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    frames: usize,
    cam: &OrbitCamera,
) -> Vec<Rgba> {
    ready(stage, lib, shot);
    let mut out = Vec::with_capacity(frames.max(1));
    for i in 0..frames.max(1) {
        if i > 0 {
            stage.step(lib, 1.0 / shot.fps.max(1.0));
        }
        out.push(picture(stage, viewport, lib, shot, cam));
    }
    out
}

/// Frames as an animated PNG that loops forever, `fps` frames a second.
pub fn apng(frames: &[Rgba], fps: f32) -> Vec<u8> {
    let Some(first) = frames.first() else { return Vec::new() };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, first.width, first.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(frames.len() as u32, 0).expect("frame count");
        let (num, den) = frame_delay(fps);
        enc.set_frame_delay(num, den).expect("delay");
        let mut w = enc.write_header().expect("writing to memory");
        for f in frames {
            w.write_image_data(&f.data).expect("writing to memory");
        }
        w.finish().expect("writing to memory");
    }
    out
}

/// A frame time as a fraction of a second with 16-bit parts.
fn frame_delay(fps: f32) -> (u16, u16) {
    let fps = fps.clamp(1.0, 240.0);
    let den = 1000u16;
    ((1000.0 / fps).round() as u16, den)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_light_sits_at_the_camera() {
        let cam = OrbitCamera { distance: 4.0, ..OrbitCamera::default() };
        assert_eq!(Shot::default().key_light(&cam), None);
        let shot = Shot { key_light: 2.0, ..Shot::default() };
        let light = shot.key_light(&cam).unwrap();
        assert_eq!(light.position, cam.camera().eye);
        assert_eq!(light.color, Vec3::ONE, "at most 1");
        assert_eq!(light.cutoff, 4.0 * KEY_LIGHT_REACH);
        assert!(!light.ambient_only);
        assert_eq!(light.priority, 1);
    }

    /// A gallery's pictures in the window are framed and lit as the
    /// command line's are by default, at their own size.
    #[test]
    fn the_thumbnail_shot_is_the_command_line_s() {
        let shot = thumbnail_shot(224);
        assert_eq!(shot.size, (224, 224));
        assert_eq!(Shot { size: (512, 512), ..shot }, Shot::default());
        assert!(shot.game_shaders);
    }

    #[test]
    fn delays() {
        assert_eq!(frame_delay(25.0), (40, 1000));
        assert_eq!(frame_delay(0.0), (1000, 1000));
    }
}
