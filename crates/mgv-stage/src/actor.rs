//! An actor: one model instance with its animation, particles, dangly
//! meshes and lights, placed in the world or hanging from another actor's
//! node.

use std::sync::Arc;

use glam::{Mat4, Vec3};
use mg_mdl::{Animation, Model};
use mg_preview::play::{self, Mode, Play, Then};
use mg_render::anim::Local;
use mg_render::dangly::Dangly;
use mg_render::particles::Particles;
use mg_render::{GpuModel, MeshState, PointLight, anim};

/// An actor's index in its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActorId(pub usize);

/// How the Timeline plays an animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayMode {
    /// Round and round.
    #[default]
    Loop,
    /// Once, then the next queued animation, or hold the last frame.
    Once,
}

impl PlayMode {
    /// The toolset's mode for it.
    pub fn mode(self) -> Mode {
        match self {
            PlayMode::Loop => Mode::Loop,
            PlayMode::Once => Mode::Once(Then::Hold),
        }
    }

    /// The Timeline's mode for one of the toolset's: anything played once
    /// is `Once`.
    pub fn of(mode: &Mode) -> PlayMode {
        match mode {
            Mode::Loop => PlayMode::Loop,
            Mode::Once(_) => PlayMode::Once,
        }
    }
}

/// What an actor is playing and where it is in it: the toolset's player
/// ([`mg_preview::play::Player`]), as the area scene plays its objects,
/// with what the Timeline does besides: a time set by hand, the mode
/// changed in place, a speed kept from one animation to the next. `None`
/// is the rest pose. Blends are the stage's (when the animation's name
/// changes), not the player's: a time set by hand does not blend.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    inner: play::Player,
    /// The Timeline's speed, for whatever plays next.
    speed: f32,
}

impl Default for Player {
    fn default() -> Player {
        Player { inner: play::Player::new(), speed: 1.0 }
    }
}

impl Player {
    /// Starts an animation from its beginning, clearing the queue (`None`:
    /// the rest pose).
    pub fn play(&mut self, animation: Option<&str>, mode: PlayMode) {
        self.play_at(animation, mode, 0.0);
    }

    fn play_at(&mut self, animation: Option<&str>, mode: PlayMode, start: f32) {
        match animation {
            Some(a) => {
                let play = Play { speed: self.speed, start, ..Play::new(a, mode.mode()) };
                self.inner.play(play);
            }
            None => self.inner.stop(),
        }
    }

    /// Plays one after another, as given ([`mg_preview::vfx::sequence`],
    /// [`crate::subject::default_sequence`]); nothing: the rest pose.
    pub fn sequence(&mut self, plays: Vec<Play>) {
        let mut plays = plays.into_iter();
        let Some(first) = plays.next() else {
            self.inner.stop();
            return;
        };
        self.inner.play(Play { speed: self.speed, ..first });
        for p in plays {
            self.inner.queue(Play { speed: self.speed, ..p });
        }
    }

    /// The animation playing (`None`: the rest pose).
    pub fn animation(&self) -> Option<&str> {
        self.inner.animation()
    }

    /// Seconds into it.
    pub fn time(&self) -> f32 {
        self.inner.time()
    }

    /// How it plays.
    pub fn mode(&self) -> PlayMode {
        self.inner.current().map_or(PlayMode::Loop, |p| PlayMode::of(&p.mode))
    }

    /// Plays what plays from `time` (seconds) in its mode, what was queued
    /// dropped.
    pub fn seek(&mut self, time: f32) {
        let paused = self.inner.paused();
        let (name, mode) = (self.animation().map(str::to_string), self.mode());
        self.play_at(name.as_deref(), mode, time.max(0.0));
        self.inner.pause(paused);
    }

    /// Plays what plays in another mode, from where it is.
    pub fn set_mode(&mut self, mode: PlayMode) {
        if mode != self.mode() {
            let paused = self.inner.paused();
            let name = self.animation().map(str::to_string);
            self.play_at(name.as_deref(), mode, self.time());
            self.inner.pause(paused);
        }
    }

    /// Playback speed (1: as made).
    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed;
        self.inner.set_speed(speed);
    }

    /// Whether time runs (not paused).
    pub fn playing(&self) -> bool {
        !self.inner.paused()
    }

    pub fn set_playing(&mut self, playing: bool) {
        self.inner.pause(!playing);
    }

    /// Played once and holding its end, nothing after it.
    pub fn held(&self) -> bool {
        self.inner.held()
    }

    /// What is queued after what plays.
    pub fn queued(&self) -> impl Iterator<Item = &Play> {
        self.inner.queued()
    }

    /// The toolset's player.
    pub fn inner(&self) -> &play::Player {
        &self.inner
    }

    /// Moves on by `dt` seconds, `find` looking an animation up.
    pub(crate) fn step<'a>(&mut self, dt: f32, find: &dyn Fn(&str) -> Option<&'a Animation>) {
        let find = |n: Option<&str>| n.and_then(find);
        self.inner.step(dt, &find, &mut Vec::new());
    }
}

/// The animations an actor can play: its model's own and its supermodels'.
#[derive(Debug, Clone, Default)]
pub struct Animations(pub Vec<(String, Arc<Model>)>);

impl Animations {
    /// The model that owns an animation (the nearest in the chain).
    pub fn owner(&self, name: &str) -> Option<&Arc<Model>> {
        self.0.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, m)| m)
    }

    pub fn find(&self, name: &str) -> Option<&Animation> {
        self.0
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .and_then(|(_, owner)| owner.animation(name))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(n, _)| n.as_str())
    }
}

/// How an actor looks beyond its model: a blueprint part's replaced
/// textures, PLT colours and environment map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    pub textures: Option<Arc<std::collections::HashMap<String, String>>>,
    pub colors: Option<[u8; 10]>,
    pub env_map: Option<String>,
}

/// Where an actor is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// In the world, at this transform.
    World(Mat4),
    /// On another actor: at one of its nodes (`None`: its origin), scaled.
    /// `follow`: turn with the node; otherwise only its position counts,
    /// turned as the parent actor is (visual effects that do not orient
    /// with their object).
    On { parent: ActorId, node: Option<usize>, scale: f32, follow: bool },
}

/// A model instance on the stage.
#[derive(Debug)]
pub struct Actor {
    /// The model's resource name (lower case), or what to call it.
    pub name: String,
    pub model: Arc<GpuModel>,
    pub animations: Animations,
    pub player: Player,
    pub placement: Placement,
    pub look: Look,
    /// Plays its parent's animation on its own nodes when it has none of
    /// its own by that name (skinned robes and cloaks, wings, tails).
    pub follows_parent: bool,
    pub visible: bool,
    /// It disappears once what it plays has ended (an animation played once
    /// with nothing after it): an instant visual effect's models, which the
    /// game removes when they have played.
    pub vanishes: bool,
    pub(crate) particles: Particles,
    pub(crate) dangly: Dangly,
    /// The model's shadow casters as meshes to draw ([`casters_view`]),
    /// made when the stage first shows them.
    pub(crate) casters: Option<Arc<GpuModel>>,
    // What the last step computed.
    pub(crate) world: Mat4,
    /// The nodes' transforms relative to their parents, for transitions.
    pub(crate) locals: Vec<Local>,
    /// A transition into the current animation.
    pub(crate) transition: Option<Transition>,
    pub(crate) pose: Arc<Vec<Mat4>>,
    pub(crate) state: Arc<MeshState>,
    pub(crate) lights: Vec<PointLight>,
    /// The animation the last step used.
    pub(crate) current: Option<Current>,
    /// Lights the actor carries besides its model's (a placeable
    /// blueprint's light): offset from its origin, colour, radius.
    pub carried: Vec<(Vec3, Vec3, f32)>,
    /// An animation it plays over whichever it plays, moving only the
    /// nodes it keys (`torchl`: a torch-bearer's left arm raised,
    /// [`mg_preview::Preview::overlay`]); the parts it wears follow it.
    pub overlay: Option<String>,
    /// The lights of its effects (its items' Light property,
    /// [`mg_preview::Preview::effect_lights`]).
    pub(crate) effect_lamps: Vec<EffectLamp>,
    /// An item held in a hand (a weapon, a shield, a torch): its emitters
    /// stand as its `equip` animation leaves them, as the client keys them
    /// (a torch's flame and smoke are born only there).
    pub held: bool,
}

/// An effect's light on an actor ([`mg_preview::EffectLight`]): the effect
/// model's light as its animation leaves it at its end, at one of the
/// actor's nodes (none: its origin) and an offset from there in the
/// actor's space, not turned by the node.
#[derive(Debug, Clone)]
pub(crate) struct EffectLamp {
    pub(crate) node: Option<usize>,
    pub(crate) offset: Vec3,
    pub(crate) lamp: anim::Lamp,
}

/// A transition from a pose into an animation over its `transtime`.
#[derive(Debug, Clone)]
pub(crate) struct Transition {
    pub(crate) from: Vec<Local>,
    pub(crate) elapsed: f32,
    pub(crate) length: f32,
}

/// The animation an actor's last step used: its name, the model that owns
/// it and the time in it.
#[derive(Debug, Clone)]
pub(crate) struct Current {
    pub(crate) name: String,
    pub(crate) owner: Arc<Model>,
    pub(crate) time: f32,
}

impl Current {
    pub(crate) fn animation(&self) -> Option<&Animation> {
        self.owner.animation(&self.name)
    }
}

/// The colour shadow casters are drawn in.
pub const CASTER_COLOR: [f32; 3] = [0.2, 0.45, 1.0];

/// A model with its shadow casters to draw in place of its visible meshes:
/// the meshes that cast a shadow without being drawn (`render 0`,
/// `shadow 1`: the invisible shells that cast for textured and skinned
/// meshes) become plain blue meshes, and everything else is not drawn.
/// Nodes keep their places, so poses and animations apply as before.
pub fn casters_view(model: &Model) -> Model {
    let mut out = model.clone();
    for node in &mut out.nodes {
        let mg_mdl::NodeKind::Mesh(m) = &mut node.kind else { continue };
        let caster = !m.render && m.shadow && !matches!(m.extra, mg_mdl::MeshExtra::Aabb(_));
        m.render = caster;
        if caster {
            m.textures = Default::default();
            m.material = None;
            m.renderhint = None;
            m.colors.clear();
            m.diffuse = CASTER_COLOR;
            m.ambient = CASTER_COLOR;
            m.specular = [0.0; 3];
            m.transparency_hint = 0;
        }
    }
    out
}

impl Actor {
    pub fn new(
        name: &str,
        model: Arc<GpuModel>,
        animations: Animations,
        placement: Placement,
    ) -> Actor {
        let particles = Particles::new(&model.model);
        let dangly = Dangly::new(&model);
        let pose = Arc::new(model.rest.clone());
        let state = Arc::new(MeshState::new(&model));
        Actor {
            name: name.to_ascii_lowercase(),
            model,
            animations,
            player: Player::default(),
            placement,
            look: Look::default(),
            follows_parent: false,
            visible: true,
            vanishes: false,
            particles,
            dangly,
            casters: None,
            world: Mat4::IDENTITY,
            locals: Vec::new(),
            transition: None,
            pose,
            state,
            lights: Vec::new(),
            current: None,
            carried: Vec::new(),
            overlay: None,
            effect_lamps: Vec::new(),
            held: false,
        }
    }

    /// Swaps in a new version of the model (an edit, a reload), keeping what
    /// it plays and where it is.
    pub fn replace_model(&mut self, model: Arc<GpuModel>, animations: Animations) {
        self.particles = Particles::new(&model.model);
        self.dangly = Dangly::new(&model);
        self.casters = None;
        self.pose = Arc::new(model.rest.clone());
        self.state = Arc::new(MeshState::new(&model));
        self.locals.clear();
        self.transition = None;
        self.model = model;
        self.animations = animations;
    }

    /// Restarts its particles (emitters fire again from nothing).
    pub fn restart_particles(&mut self) {
        self.particles = Particles::new(&self.model.model);
    }

    /// World transform from the last step.
    pub fn world(&self) -> Mat4 {
        self.world
    }

    /// Model-space node transforms from the last step.
    pub fn pose(&self) -> &[Mat4] {
        &self.pose
    }

    /// The animation and time the last step used.
    pub fn current(&self) -> Option<(&str, f32)> {
        self.current.as_ref().map(|c| (c.name.as_str(), c.time))
    }

    /// The lights the last step produced (world space).
    pub fn lights(&self) -> &[PointLight] {
        &self.lights
    }

    /// Whether particles are showing.
    pub fn particles_live(&self) -> bool {
        self.particles.live()
    }

    /// Whether a dangly mesh is still swinging.
    pub fn dangly_moving(&self) -> bool {
        self.dangly.moving()
    }

    /// Advances the player by `dt` seconds of real time; returns the
    /// animation to sample and the time in it.
    pub(crate) fn advance(&mut self, dt: f32) -> Option<(String, f32)> {
        let animations = &self.animations;
        self.player.step(dt, &|n| animations.find(n));
        if self.vanishes && self.player.held() {
            self.visible = false;
        }
        let name = self.player.animation()?.to_string();
        self.animations.find(&name)?;
        Some((name, self.player.time()))
    }

    /// The nodes' transforms (relative to their parents) and the mesh state
    /// for an animation at a time, `over` played over it (its overlay; at
    /// rest, none).
    pub(crate) fn sample(
        &self,
        anim: Option<&Animation>,
        over: Option<&Animation>,
        t: f32,
    ) -> (Vec<Local>, MeshState) {
        let model = &self.model.model;
        match anim {
            Some(a) => {
                let layers: Vec<&Animation> = std::iter::once(a).chain(over).collect();
                (anim::locals_layers(model, &layers, t), anim::mesh_state(&self.model, a, t))
            }
            None => (anim::rest_locals(model), MeshState::new(&self.model)),
        }
    }

    /// [`Actor::sample`] for a part worn by another (a robe, a cloak), the
    /// wearer's animation at the wearer's scale (`worn`: its
    /// `setanimationscale`), as the game moves a worn model with the body's
    /// bones. A robe's own model says 1: a dwarf's (0.66) played at a
    /// human's size, its hem below the feet and its collar over the head.
    /// The part's very own animations keep theirs.
    /// The wearer's overlay (`over`) moves it too: a robe's sleeve follows
    /// a torch-bearer's raised arm.
    pub(crate) fn sample_worn(
        &self,
        anim: Option<&Animation>,
        over: Option<&Animation>,
        t: f32,
        worn: f32,
    ) -> (Vec<Local>, MeshState) {
        let Some(a) = anim else { return self.sample(anim, None, t) };
        let model = &self.model.model;
        // (The toolset gives the worn pose composed: back to each node's
        // place relative to its parent, for the transitions.)
        let layers: Vec<(&Animation, f32)> =
            std::iter::once((a, worn)).chain(over.map(|o| (o, worn))).collect();
        let pose = anim::pose_worn_layers(model, &layers, t);
        let locals = model
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let own = pose.get(i).copied().unwrap_or(Mat4::IDENTITY);
                let parent = n.parent.filter(|&p| p < i).and_then(|p| pose.get(p).copied());
                let local = parent.map_or(own, |p| p.inverse() * own);
                let (scale, rotation, position) = local.to_scale_rotation_translation();
                Local { position, rotation, scale: scale.x }
            })
            .collect();
        (locals, anim::mesh_state(&self.model, a, t))
    }

    /// The pose for this step: `locals`, or on the way to them from the
    /// last pose when the animation changed (over the new one's
    /// `transtime`, as the game blends).
    pub(crate) fn transition(
        &mut self,
        changed_to: Option<Option<&Animation>>,
        mut locals: Vec<Local>,
        dt: f32,
    ) -> Vec<Mat4> {
        if let Some(anim) = changed_to {
            let length = anim.map_or(0.0, |a| a.transtime);
            self.transition = (length > 0.0 && self.locals.len() == locals.len())
                .then(|| Transition { from: self.locals.clone(), elapsed: 0.0, length });
        }
        if let Some(t) = &mut self.transition {
            t.elapsed += dt;
            if t.elapsed >= t.length {
                self.transition = None;
            } else {
                locals = anim::blend(&t.from, &locals, t.elapsed / t.length);
            }
        }
        let pose = anim::compose(&self.model.model, &locals);
        self.locals = locals;
        pose
    }

    /// Model bounds in world space for the last step's pose (meshes' boxes
    /// through their nodes).
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for m in &self.model.meshes {
            let node = self.pose.get(m.node).copied().unwrap_or(Mat4::IDENTITY);
            let to = self.world * node;
            for c in 0..8 {
                let p = Vec3::new(
                    if c & 1 == 0 { m.min.x } else { m.max.x },
                    if c & 2 == 0 { m.min.y } else { m.max.y },
                    if c & 4 == 0 { m.min.z } else { m.max.z },
                );
                let w = to.transform_point3(p);
                min = min.min(w);
                max = max.max(w);
            }
        }
        (min.x <= max.x).then_some((min, max))
    }
}

/// The animation and time an actor's emitters are keyed by: a held item's
/// `equip` as it ends ([`Actor::held`], of its `model`), else what it
/// plays.
pub(crate) fn emitter_keys<'a>(
    held: bool,
    model: &'a Model,
    anim: Option<&'a Animation>,
    t: f32,
) -> (Option<&'a Animation>, f32) {
    match held.then(|| model.animation("equip")).flatten() {
        Some(equip) => (Some(equip), equip.length),
        None => (anim, t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only meshes that cast without being drawn show, plain and blue.
    #[test]
    fn casters_take_the_visible_meshes_place() {
        let mesh = |name: &str, render: u8, shadow: u8| {
            format!(
                "node trimesh {name}\n  parent m\n  render {render}\n  shadow {shadow}\n  \
                 bitmap wood\n  verts 3\n    0 0 0\n    1 0 0\n    0 1 0\n  \
                 faces 1\n    0 1 2 1 0 0 0 0\nendnode\n"
            )
        };
        let text = format!(
            "newmodel m\nsetsupermodel m NULL\nbeginmodelgeom m\n\
             node dummy m\n  parent NULL\nendnode\n{}{}{}endmodelgeom m\ndonemodel m\n",
            mesh("seen", 1, 0),
            mesh("caster", 0, 1),
            mesh("neither", 0, 0)
        );
        let model = Model::read(text.as_bytes()).unwrap();
        let view = casters_view(&model);
        let of = |name: &str| view.nodes[view.node(name).unwrap()].mesh().unwrap();
        assert!(!of("seen").render && !of("neither").render);
        let caster = of("caster");
        assert!(caster.render && caster.textures[0].is_none());
        assert_eq!(caster.diffuse, CASTER_COLOR);
        assert_eq!(view.nodes.len(), model.nodes.len(), "nodes keep their places");
    }

    #[test]
    fn the_timeline_sets_the_time_and_the_mode_in_place() {
        let mut p = Player::default();
        p.set_speed(2.0);
        p.sequence(vec![
            Play::new("impact", Mode::Once(Then::Hold)),
            Play::new("duration", Mode::Loop),
        ]);
        assert_eq!(p.animation(), Some("impact"));
        assert_eq!(p.mode(), PlayMode::Once);
        assert_eq!(p.queued().map(|q| q.animation.as_str()).collect::<Vec<_>>(), ["duration"]);
        p.set_playing(false);
        p.seek(0.5);
        assert_eq!((p.animation(), p.time(), p.playing()), (Some("impact"), 0.5, false));
        p.set_mode(PlayMode::Loop);
        assert_eq!((p.mode(), p.time(), p.speed()), (PlayMode::Loop, 0.5, 2.0));
        assert_eq!(p.queued().count(), 0, "set by hand, what was queued is dropped");
        p.sequence(Vec::new());
        assert_eq!(p.animation(), None);
    }
}
