//! How long a moving picture of the stage lasts, by what plays on it, and
//! its frames drawn one by one into a [`crate::movie::Movie`] (`mgv
//! animate`): an animation as long as it is; a visual effect's whole
//! sequence ([`effect_length`]); emitters alone as long as their longest
//! particle lives ([`emitter_life`]).

use glam::Vec3;
use mg_image::Rgba;
use mgv_library::Library;

use crate::camera::OrbitCamera;
use crate::headless::{Shot, picture, ready};
use crate::{ActorId, Stage, Viewport};

/// Seconds an animation of an actor lasts, as made.
pub fn animation_length(stage: &Stage, actor: ActorId, name: &str) -> Option<f32> {
    stage.actor(actor)?.animations.find(name).map(|a| a.length)
}

/// Seconds a visual effect's whole sequence lasts, as its actors were
/// started ([`crate::vfx::apply`], `mg_preview::vfx::sequence`): for each,
/// what it plays once and then, once, what it loops (each at its speed);
/// the longest of them. 0 where none plays anything.
pub fn effect_length(stage: &Stage, actors: &[ActorId]) -> f32 {
    let one = |id: &ActorId| {
        let Some(a) = stage.actor(*id) else { return 0.0 };
        let p = a.player.inner();
        (p.current().into_iter().chain(p.queued()))
            .map(|play| {
                let length = a.animations.find(&play.animation).map_or(0.0, |x| x.length);
                length / play.speed.max(0.01)
            })
            .sum::<f32>()
    };
    actors.iter().map(one).fold(0.0, f32::max)
}

/// The longest a particle of the stage's emitters lives (their
/// `lifeExp`, seconds), where any of the shown models has an emitter: a
/// clip of emitters alone lasts that long, after as long again to fill
/// (so its first frame is not empty), which shows every particle's whole
/// life. A `lifeExp` of -1 (forever) or of nothing counts as 1 s; the
/// whole is kept to 0.5–10 s.
pub fn emitter_life(stage: &Stage) -> Option<f32> {
    let mut life: Option<f32> = None;
    for a in stage.actors().iter().filter(|a| a.visible) {
        for n in &a.model.model.nodes {
            if let mg_mdl::NodeKind::Emitter(_) = n.kind {
                let l = n.value("lifeexp").and_then(|v| v.first().copied()).unwrap_or(1.0);
                let l = if l > 0.0 { l } else { 1.0 };
                life = Some(life.map_or(l, |m: f32| m.max(l)));
            }
        }
    }
    life.map(|l| l.clamp(0.5, 10.0))
}

/// How many frames `seconds` takes at the shot's speed (at least one).
pub fn frame_count(shot: &Shot, seconds: f32) -> usize {
    ((seconds * shot.fps.max(1.0)).round() as usize).max(1)
}

/// Draws `frames` frames of the stage from `cam`, the first at the shot's
/// time and each `1 / fps` later, as [`crate::headless::clip`] does, and
/// gives each to `each` as it is drawn (none is kept). Stops at the first
/// error `each` returns.
pub fn clip_each<E>(
    stage: &mut Stage,
    viewport: &mut Viewport,
    lib: &Library,
    shot: &Shot,
    frames: usize,
    cam: &OrbitCamera,
    mut each: impl FnMut(Rgba) -> Result<(), E>,
) -> Result<(), E> {
    ready(stage, lib, shot);
    for i in 0..frames.max(1) {
        if i > 0 {
            stage.step(lib, 1.0 / shot.fps.max(1.0));
        }
        each(picture(stage, viewport, lib, shot, cam))?;
    }
    Ok(())
}

/// The corners of a box, for framing a camera on it.
pub fn corners(lo: Vec3, hi: Vec3) -> Vec<Vec3> {
    (0..8)
        .map(|i| Vec3::select(glam::BVec3::new(i & 1 != 0, i & 2 != 0, i & 4 != 0), hi, lo))
        .collect()
}
