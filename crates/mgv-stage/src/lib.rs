//! What the viewer shows, without a window.
//!
//! A [`Stage`] holds [`Actor`]s: model instances with their animation,
//! particles, dangly meshes and lights, each placed in the world or hanging
//! from another actor's node. A plain model is one actor; a blueprint is a
//! base actor with its parts (body parts, equipment, wings, tails); a
//! visual effect is actors hanging from its target's hooks. Unlike the
//! toolset's `Composed`, every actor runs its own particles and dangly
//! meshes (a preview's swing through `Composed::swing`).
//!
//! Time is explicit: [`Stage::step`] advances everything by `dt`, and
//! [`Stage::scene`] gives the renderer's scene for a camera. Windows feed
//! their frame time; headless renders step at fixed intervals, so the same
//! request gives the same image (particles use a fixed seed).

pub mod actor;
pub mod animate;
pub mod area;
pub mod backdrop;
pub mod camera;
pub mod headless;
pub mod lighting;
pub mod movie;
pub mod overlay;
pub mod posed;
pub mod render;
pub mod sky;
pub mod subject;
pub mod textures;
pub mod vfx;

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use mg_mdl::Model;
use mg_preview::compose::{Composed, Pose, Swing};
use mg_preview::{EffectLight, Preview};
use mg_render::{Gpu, GpuModel, Instance, MeshState, PointLight, Scene, anim};
use mgv_library::Library;
use thiserror::Error;

pub use actor::{Actor, ActorId, Animations, Look, Placement, PlayMode, Player};
pub use backdrop::{Backdrop, Fit};
pub use camera::OrbitCamera;
pub use lighting::Lighting;
pub use mg_image::Rgba;
pub use mg_preview::play::{Mode, Play, Then};
pub use render::{Viewport, set_shader_cache, shader_cache_dir};

/// The game's own shaders draw unless switched off, as in Moonglow
/// Toolset (its `GAME_SHADERS_BY_DEFAULT`): compiled from the game's
/// files and the haks added, a hak's replacements of the stock ones and
/// the custom shaders materials name; Moonglow's own shader draws what
/// does not compile.
pub const GAME_SHADERS_BY_DEFAULT: bool = true;

use actor::{Current, EffectLamp};

#[derive(Debug, Error)]
pub enum StageError {
    #[error("model {0} not found or not readable")]
    NoModel(String),
    #[error("{0}")]
    Unreadable(String),
    #[error("the viewer does not show {0} in 3D")]
    NotShown(String),
}

/// What [`Stage::add_preview`] added.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    /// The base actor; the parts follow it.
    pub base: ActorId,
    pub parts: Vec<ActorId>,
    /// Models the preview names that could not be loaded.
    pub missing: Vec<String>,
}

/// Everything shown, and its lighting.
#[derive(Debug)]
pub struct Stage {
    gpu: Gpu,
    actors: Vec<Actor>,
    /// Chunk emitters' models, by name.
    chunk_models: HashMap<String, Option<Arc<GpuModel>>>,
    /// Chunk particles from the last step.
    chunks: Vec<Instance>,
    pub lighting: Lighting,
    /// Light the scene with the models' own light nodes.
    pub model_lights: bool,
    /// Seconds stepped since the stage was filled.
    pub elapsed: f32,
    /// Walkmeshes shown with the models (overlays only; the renderer does
    /// not draw them).
    pub walkmeshes: Vec<posed::Walkmesh>,
    /// Which way what is shown faces (yaw, radians around Z from +X), for
    /// the camera's views ([`subject::front`]).
    pub front: f32,
    /// Draw the models' shadow casters (`render 0`, `shadow 1`) in blue in
    /// place of their visible meshes ([`actor::casters_view`]).
    pub casters: bool,
    /// The models cast the area light's shadow on a ground under them, the
    /// ground itself unseen ([`ground`]): the window's Shadow switch, as
    /// Moonglow Toolset's model viewer has it. Off for pictures, as the
    /// toolset's thumbnails and galleries draw none.
    pub shadow: bool,
    /// The box around what is shown at rest, where the ground lies: taken
    /// at the first step after what is shown changed.
    rest_box: Option<(Vec3, Vec3)>,
    /// The ground's models, each in the background colour it was made
    /// for: the background's, and black and mid-gray for a backdrop's
    /// drawings ([`Stage::scene_on`]).
    grounds: Vec<([f32; 3], Arc<GpuModel>)>,
    /// The previews shown, each drawn through the toolset's `Composed`.
    figures: Vec<Figure>,
    /// The skybox about the stage, by its model's name ([`sky`]): kept
    /// while what is shown changes.
    sky: Option<(String, Arc<GpuModel>)>,
    /// The horizon fade over it ([`sky::FADE`]), once loaded.
    sky_fade: Option<Arc<GpuModel>>,
}

/// The models a figure loaded, by name.
type Loaded = Vec<(String, Arc<Model>)>;

/// A blueprint's or a 2DA row's look drawn as the toolset draws it
/// (`mg_preview::compose::Composed`, as the area scene does): its base and
/// parts posed together by the toolset's rules (a part with none of the
/// animation plays none; a part whose node the base lacks is not drawn),
/// each of its models an actor the stage writes the pose of, so that the
/// Outliner, picking, overlays and effects' hooks see it as they see any
/// actor. Its base actor's player is what it plays.
#[derive(Debug)]
pub(crate) struct Figure {
    composed: Arc<Composed>,
    preview: Preview,
    transform: Mat4,
    /// Its actors: the base, then `Composed`'s parts in its order.
    actors: Vec<ActorId>,
    /// The models it loaded by name, to tell when a reload changed one.
    loaded: Loaded,
    /// What it drew last: the animation (`None`: the rest pose) and time.
    last: Option<(Option<String>, f32)>,
    /// The pose drawn last, a blend's start when the animation changes.
    drawn: Option<Pose>,
    /// A blend into what plays (as the stage blends an actor: when the
    /// animation's name changes, over its `transtime`): from, seconds since,
    /// its length.
    blend: Option<(Pose, f32, f32)>,
    /// Its dangly meshes' swing (`Composed::swing`).
    swing: Swing,
}

impl Figure {
    /// Its `Composed`, loading the preview's models through the library and
    /// noting which it loaded.
    fn compose(gpu: &Gpu, lib: &Library, preview: &Preview) -> Option<(Composed, Loaded)> {
        let loaded = std::sync::Mutex::new(Vec::new());
        let load = |n: &str| {
            let m = lib.model(n);
            if let (Some(m), Ok(mut l)) = (&m, loaded.lock()) {
                l.push((n.to_ascii_lowercase(), m.clone()));
            }
            m
        };
        let composed = Composed::new(gpu, preview, &load)?;
        Some((composed, loaded.into_inner().unwrap_or_default()))
    }
}

/// How dark the models' shadow is on the ground (an area's Shadow
/// Opacity, of 1), as the toolset's model viewer has it: an area's 0.35
/// reads faintly on the dark background.
pub const GROUND_SHADOW_OPACITY: f32 = 0.6;

/// The ground the models cast their shadow on ([`Stage::shadow`]): a 2 m
/// square about the origin at height 0, facing up alone (seen from below,
/// the model shows whole), unlit and of the background's colour, so that
/// it is unseen but for the shadow on it. The toolset's model viewer's.
fn ground_model(background: [f32; 3]) -> Model {
    use mg_mdl::{Face, Mesh, Node, NodeKind};
    let mesh = Mesh {
        diffuse: background,
        ambient: background,
        render: true,
        vertices: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        uvs: [vec![[0.0, 0.0]; 4], vec![], vec![], vec![]],
        faces: vec![
            Face { vertices: [0, 1, 2], material: 0 },
            Face { vertices: [0, 2, 3], material: 0 },
        ],
        source: vec![0, 1, 2, 3],
        shadow: false,
        ..Default::default()
    };
    let mut root = mg_mdl::Node::new("mgv_ground", NodeKind::Dummy);
    root.children = vec![1];
    let mut m = Node::new("ground", NodeKind::Mesh(Box::new(mesh)));
    m.parent = Some(0);
    Model {
        name: "mgv_ground".into(),
        animation_scale: 1.0,
        nodes: vec![root, m],
        ..Default::default()
    }
}

/// The ground under what is shown, whose box at rest is `(min, max)`: at
/// the box's foot, or at the origin's height where the box is above it (a
/// model hung or floating casts down to where it stands), a centimetre
/// below so that a flat base on it does not meet it, wide enough for a
/// shadow about as long as the model is tall.
fn ground(model: Arc<GpuModel>, (min, max): (Vec3, Vec3)) -> Instance {
    let size = max - min;
    let half = size.x.max(size.y).max(size.z) * 1.5 + 0.5;
    let middle = (min + max) * 0.5;
    let at = Vec3::new(middle.x, middle.y, min.z.min(0.0) - 0.01);
    Instance {
        unlit: true,
        receives_shadows: true,
        casts_shadows: false,
        ..Instance::new(model, Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(half)))
    }
}

/// The floor under a sky, for an eye at `eye`: the ground's model in the
/// background's color under the eye, a little under the ground (whose
/// shadow it leaves to it), lit by nothing and shadowed by nothing, as
/// far as [`sky::floor_reach`]: to where the sky's fade is whole. What
/// lies below the horizon is the background's color then, the fade going
/// into it, as the area view's goes into the fog's over the tiles.
fn floor(model: Arc<GpuModel>, height: f32, eye: Vec3) -> Instance {
    let at = Vec3::new(eye.x, eye.y, height - 0.05);
    let reach = sky::floor_reach(eye.z - height);
    Instance {
        unlit: true,
        receives_shadows: false,
        casts_shadows: false,
        ..Instance::new(model, Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(reach)))
    }
}

impl Stage {
    pub fn new(gpu: Gpu) -> Stage {
        Stage {
            gpu,
            actors: Vec::new(),
            chunk_models: HashMap::new(),
            chunks: Vec::new(),
            lighting: Lighting::studio(),
            model_lights: true,
            elapsed: 0.0,
            walkmeshes: Vec::new(),
            front: subject::FACING_Y,
            casters: false,
            shadow: false,
            rest_box: None,
            grounds: Vec::new(),
            figures: Vec::new(),
            sky: None,
            sky_fade: None,
        }
    }

    /// Puts a skybox about the stage (a model's name: [`sky::resolve`]
    /// finds it from a row of `skyboxes.2da`), or takes it away. The
    /// same one again loads nothing.
    pub fn set_sky(&mut self, lib: &Library, model: Option<&str>) -> Result<(), StageError> {
        let Some(name) = model.map(str::to_ascii_lowercase) else {
            self.sky = None;
            return Ok(());
        };
        if self.sky.as_ref().is_some_and(|(n, _)| *n == name) {
            return Ok(());
        }
        let m = lib.model(&name).ok_or_else(|| StageError::NoModel(name.clone()))?;
        self.sky = Some((name, Arc::new(GpuModel::new(&self.gpu, m))));
        if self.sky_fade.is_none() {
            self.sky_fade = lib.model(sky::FADE).map(|m| Arc::new(GpuModel::new(&self.gpu, m)));
        }
        Ok(())
    }

    /// The skybox's model, if one is about the stage.
    pub fn sky(&self) -> Option<&str> {
        self.sky.as_ref().map(|(n, _)| n.as_str())
    }

    /// The renderer's camera for an orbit camera: it sees as far as a
    /// skybox reaches while one is on ([`sky::SKY_FAR`]).
    pub fn camera(&self, cam: &OrbitCamera) -> mg_render::Camera {
        let mut c = cam.camera();
        if self.sky.is_some() {
            c.far = c.far.max(sky::SKY_FAR);
        }
        c
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Removes every actor.
    pub fn clear(&mut self) {
        self.actors.clear();
        self.figures.clear();
        self.chunks.clear();
        self.chunk_models.clear();
        self.walkmeshes.clear();
        self.elapsed = 0.0;
        self.front = subject::FACING_Y;
        self.rest_box = None;
    }

    pub fn actors(&self) -> &[Actor] {
        &self.actors
    }

    pub fn actor(&self, id: ActorId) -> Option<&Actor> {
        self.actors.get(id.0)
    }

    pub fn actor_mut(&mut self, id: ActorId) -> Option<&mut Actor> {
        self.actors.get_mut(id.0)
    }

    pub fn is_empty(&self) -> bool {
        self.actors.is_empty()
    }

    /// An actor for a model, ready to add (its animations found through the
    /// library's supermodels).
    pub fn actor_for(
        &self,
        lib: &Library,
        name: &str,
        model: Arc<Model>,
        placement: Placement,
    ) -> Actor {
        let animations = Animations(anim::animations(&model, &|n| lib.model(n)));
        let gpu_model = Arc::new(GpuModel::new(&self.gpu, model));
        Actor::new(name, gpu_model, animations, placement)
    }

    /// Adds an actor. One that hangs from another must come after it.
    pub fn add(&mut self, actor: Actor) -> ActorId {
        if let Placement::On { parent, .. } = actor.placement {
            assert!(parent.0 < self.actors.len(), "a parent comes before its children");
        }
        self.actors.push(actor);
        self.rest_box = None;
        ActorId(self.actors.len() - 1)
    }

    /// Adds a model by resource name, in the world.
    pub fn add_model(
        &mut self,
        lib: &Library,
        name: &str,
        transform: Mat4,
    ) -> Result<ActorId, StageError> {
        let model = lib.model(name).ok_or_else(|| StageError::NoModel(name.to_string()))?;
        let actor = self.actor_for(lib, name, model, Placement::World(transform));
        Ok(self.add(actor))
    }

    /// Adds a blueprint's or a 2DA row's preview: its base in the world,
    /// its parts on the base, as the toolset's `Composed` draws them
    /// ([`Figure`]), playing its idle animation.
    pub fn add_preview(
        &mut self,
        lib: &Library,
        preview: &Preview,
        transform: Mat4,
    ) -> Result<Added, StageError> {
        let (composed, loaded) = Figure::compose(&self.gpu, lib, preview)
            .ok_or_else(|| StageError::NoModel(preview.base.model.clone()))?;
        let figure = self.figures.len();
        // (The toolset's look of each, its renames of a worn part's
        // textures taken as the viewer takes them: `textures::worn_renames`.)
        let rest = composed.instances(None, 0.0, transform);
        let mut ids = Vec::new();
        for (i, gm) in composed.models().enumerate() {
            let base = i == 0;
            let name = if base { preview.base.model.clone() } else { gm.model.name.clone() };
            let animations = match base {
                true => Animations(anim::animations(&gm.model, &|n| lib.model(n))),
                false => Animations::default(),
            };
            let at = if base { transform } else { Mat4::IDENTITY };
            let mut actor = Actor::new(&name, gm.clone(), animations, Placement::World(at));
            if let Some(inst) = rest.get(i) {
                let renames =
                    inst.textures.as_deref().map(|t| textures::worn_renames(lib.resman(), t));
                let renames = renames.unwrap_or_default();
                actor.look = Look {
                    textures: (!renames.is_empty()).then(|| Arc::new(renames)),
                    colors: inst.plt_colors,
                    env_map: inst.env_map.clone(),
                };
            }
            actor.figure = Some(figure);
            ids.push(self.add(actor));
        }
        let base = ids[0];
        let a = &mut self.actors[base.0];
        if let Some(idle) = composed.idle.as_deref()
            && composed.timed_by(Some(idle)).is_some()
        {
            a.player.play(Some(idle), PlayMode::Loop);
        }
        a.carried = preview.lights.iter().map(|l| (l.offset, l.color, l.radius)).collect();
        a.effect_lamps = effect_lamps(lib, &a.model.model, &preview.effect_lights);
        let missing = composed.missing.clone();
        self.figures.push(Figure {
            composed: Arc::new(composed),
            preview: preview.clone(),
            transform,
            actors: ids.clone(),
            loaded,
            last: None,
            drawn: None,
            blend: None,
            swing: Swing::default(),
        });
        Ok(Added { base, parts: ids[1..].to_vec(), missing })
    }

    /// Advances everything by `dt` seconds.
    pub fn step(&mut self, lib: &Library, dt: f32) {
        let dt = dt.max(0.0);
        self.elapsed += dt;
        let main_lights = self.lighting.main_lights;
        let main_light = |slot: usize| main_lights.get(slot).copied().flatten();
        if self.casters {
            for a in self.actors.iter_mut().filter(|a| a.casters.is_none()) {
                let view = Arc::new(actor::casters_view(&a.model.model));
                a.casters = Some(Arc::new(GpuModel::new(&self.gpu, view)));
            }
        }
        let mut chunk_requests = Vec::new();
        for fig in &mut self.figures {
            let c = fig.composed.clone();
            let Some(base) = self.actors.get_mut(fig.actors[0].0) else { continue };
            base.player.step(dt, &|n| c.timed_by(Some(n)));
            let asked = base.player.animation().map(str::to_string);
            let t = base.player.time();
            let step_dt = if base.player.playing() { dt * base.player.speed() } else { 0.0 };
            base.current = asked.as_deref().and_then(|n| {
                let owner = base.animations.owner(n)?.clone();
                Some(Current { name: n.to_string(), owner, time: t })
            });
            let asked = asked.as_deref();
            let to = c.sample(asked, t);
            if fig.last.as_ref().map(|(n, _)| n.as_deref()) != Some(asked) {
                let length = asked.and_then(|n| c.animation(Some(n))).map_or(0.0, |a| a.transtime);
                fig.blend =
                    fig.drawn.take().filter(|_| length > 0.0).map(|from| (from, 0.0, length));
            }
            let mut blended = false;
            let pose = match &mut fig.blend {
                Some((from, elapsed, length)) => {
                    *elapsed += step_dt;
                    blended = *elapsed < *length;
                    if blended { c.blend(from, &to, *elapsed / *length) } else { to }
                }
                None => to,
            };
            if !blended {
                fig.blend = None;
            }
            // (The toolset's swing, in the model's space, as the client's.)
            c.swing(&mut fig.swing, &pose, step_dt, Vec3::ZERO);
            let instances = c.instances_swung(&pose, &fig.swing, asked, t, fig.transform);
            let emitting = c.emitting(asked, t);
            fig.drawn = Some(pose);
            fig.last = Some((asked.map(str::to_string), t));
            for (k, (&id, inst)) in fig.actors.iter().zip(instances).enumerate() {
                let Some(a) = self.actors.get_mut(id.0) else { continue };
                let world = inst.transform;
                let pose = inst.pose.clone().unwrap_or_else(|| Arc::new(a.model.rest.clone()));
                let state =
                    inst.state.clone().unwrap_or_else(|| Arc::new(MeshState::new(&a.model)));
                for e in emitting.iter().filter(|e| e.source == k) {
                    let (kt, at) = (e.held_at.unwrap_or(t), fig.transform * e.transform);
                    a.particles.update(e.model, e.animation, kt, step_dt, &e.pose, at);
                    chunk_requests.extend(a.particles.chunks(
                        e.model,
                        e.animation,
                        kt,
                        &e.pose,
                        at,
                    ));
                }
                let anim = if k == 0 { asked.and_then(|n| c.animation(Some(n))) } else { None };
                let mut lights = anim::lights(&a.model.model, anim, t, &pose, world, &main_light);
                lights.extend(carried_lights(a, &pose, world, &main_light));
                a.world = world;
                a.pose = pose;
                a.state = state;
                a.lights = lights;
                a.drawn = Some(Instance { textures: a.look.textures.clone(), ..inst });
            }
        }
        for i in 0..self.actors.len() {
            let (before, rest) = self.actors.split_at_mut(i);
            let actor = &mut rest[0];
            if actor.figure.is_some() {
                continue;
            }
            let parent = match actor.placement {
                Placement::On { parent, node, scale, follow } => {
                    before.get(parent.0).map(|p| (p, node, scale, follow))
                }
                Placement::World(_) => None,
            };

            // What it plays.
            let current = actor.advance(dt).and_then(|(name, time)| {
                let owner = actor.animations.owner(&name)?.clone();
                Some(Current { name, owner, time })
            });
            let step_dt = if actor.player.playing() { dt * actor.player.speed() } else { 0.0 };
            let anim = current.as_ref().and_then(Current::animation);
            let t = current.as_ref().map_or(0.0, |c| c.time);
            let (locals, mut state) = actor.sample(anim, None, t);
            let name = |c: &Option<Current>| c.as_ref().map(|c| c.name.to_ascii_lowercase());
            let changed = (name(&current) != name(&actor.current)).then_some(anim);
            let pose = actor.transition(changed, locals, step_dt);

            let world = match (actor.placement, parent) {
                (Placement::World(m), _) => m,
                (Placement::On { .. }, Some((p, node, scale, follow))) => {
                    let at = node.and_then(|n| p.pose.get(n).copied()).unwrap_or(Mat4::IDENTITY);
                    let hook = p.world * at;
                    let hook = if follow {
                        hook
                    } else {
                        // Where the node is, turned as the parent is.
                        let (_, turn, _) = p.world.to_scale_rotation_translation();
                        Mat4::from_rotation_translation(turn, hook.w_axis.truncate())
                    };
                    hook * Mat4::from_scale(Vec3::splat(scale))
                }
                (Placement::On { .. }, None) => Mat4::IDENTITY,
            };

            // (Swung in the model's own space: its moving through the world,
            // or with what it hangs on, swings nothing, as in the client.)
            actor.dangly.update(step_dt, &pose, Mat4::IDENTITY, Vec3::ZERO);
            actor.dangly.apply(&mut state, &pose, Mat4::IDENTITY);
            let model = actor.model.model.clone();
            actor.particles.update(&model, anim, t, step_dt, &pose, world);
            for c in actor.particles.chunks(&model, anim, t, &pose, world) {
                chunk_requests.push(c);
            }
            let mut lights = anim::lights(&model, anim, t, &pose, world, &main_light);
            lights.extend(carried_lights(actor, &pose, world, &main_light));

            actor.world = world;
            actor.pose = Arc::new(pose);
            actor.state = Arc::new(state);
            actor.lights = lights;
            actor.current = current;
        }

        self.chunks.clear();
        for c in chunk_requests {
            let gpu = &self.gpu;
            let gm = self
                .chunk_models
                .entry(c.model.clone())
                .or_insert_with(|| lib.model(&c.model).map(|m| Arc::new(GpuModel::new(gpu, m))))
                .clone();
            if let Some(gm) = gm {
                self.chunks.push(Instance::new(gm, c.transform));
            }
        }
        // (The ground under it, with the Shadow switch on: where it stood
        // at its first step, in the background's colour; and the floor
        // under a sky, of the same model.)
        if self.shadow || self.sky.is_some() {
            if self.rest_box.is_none() {
                self.rest_box = self.bounds();
            }
            let wanted = [self.lighting.background, backdrop::ON_BLACK, backdrop::ON_GRAY];
            self.grounds.retain(|(b, _)| wanted.contains(b));
            for bg in wanted {
                if !self.grounds.iter().any(|(b, _)| *b == bg) {
                    let model = Arc::new(ground_model(bg));
                    self.grounds.push((bg, Arc::new(GpuModel::new(&self.gpu, model))));
                }
            }
        }
    }

    /// The renderer's scene, for a camera with this view matrix (particles
    /// face it).
    pub fn scene(&self, view: Mat4) -> Scene {
        self.scene_on(view, self.lighting.background)
    }

    /// [`Stage::scene`] on another background color, the ground in it too
    /// (unseen but for the shadow on it): one of the backdrop's drawings,
    /// on black or on mid-gray, or the background's own.
    pub fn scene_on(&self, view: Mat4, background: [f32; 3]) -> Scene {
        let mut instances = Vec::new();
        let mut particles = Vec::new();
        let mut lights = self.lighting.lights.clone();
        for a in self.actors.iter().filter(|a| a.visible) {
            let anim = a.current.as_ref().and_then(Current::animation);
            let t = a.current.as_ref().map_or(0.0, |c| c.time);
            if self.casters {
                // The casters alone, posed as the model is.
                if let Some(c) = &a.casters {
                    instances.push(Instance {
                        pose: Some(a.pose.clone()),
                        ..Instance::new(c.clone(), a.world)
                    });
                }
                continue;
            }
            if let Some(drawn) = &a.drawn {
                instances.push(drawn.clone());
            } else {
                instances.push(Instance {
                    pose: Some(a.pose.clone()),
                    state: Some(a.state.clone()),
                    env_map: a.look.env_map.clone(),
                    plt_colors: a.look.colors,
                    textures: a.look.textures.clone(),
                    ..Instance::new(a.model.clone(), a.world)
                });
            }
            // (A figure's particles are its `Composed`'s: below.)
            if a.figure.is_none() {
                particles.extend(a.particles.batches(
                    &a.model.model,
                    anim,
                    t,
                    &a.pose,
                    a.world,
                    view,
                ));
            }
            if self.model_lights {
                lights.extend(a.lights.iter().cloned());
            }
        }
        if !self.casters {
            for fig in &self.figures {
                let Some((asked, t)) = &fig.last else { continue };
                for e in fig.composed.emitting(asked.as_deref(), *t) {
                    let Some(a) = fig.actors.get(e.source).and_then(|id| self.actors.get(id.0))
                    else {
                        continue;
                    };
                    if a.visible {
                        let (kt, at) = (e.held_at.unwrap_or(*t), fig.transform * e.transform);
                        particles.extend(a.particles.batches(
                            e.model,
                            e.animation,
                            kt,
                            &e.pose,
                            at,
                            view,
                        ));
                    }
                }
            }
            instances.extend(self.chunks.iter().cloned());
        }
        let model = self.grounds.iter().find(|(b, _)| *b == background).map(|(_, m)| m);
        let ground = match (model, self.rest_box) {
            (Some(model), Some(rest)) if self.shadow && !self.casters => {
                Some(ground(model.clone(), rest))
            }
            _ => None,
        };
        instances.extend(ground.clone());
        if let (Some(_), Some(model)) = (&self.sky, model) {
            let height = self.rest_box.map_or(0.0, |(min, _)| min.z.min(0.0));
            instances.push(floor(model.clone(), height, view.inverse().w_axis.truncate()));
        }
        Scene {
            instances,
            lights,
            area: self.lighting.area,
            fog: self.lighting.fog,
            background,
            particles,
            env_map: self.lighting.env_map.clone(),
            // (On the ground the models stand on, the renderer putting it
            // about the camera's eye from there; its fade in the
            // background's color, as the area view's is in the fog's.)
            sky: self.sky.as_ref().map(|(_, m)| Instance::new(m.clone(), Mat4::IDENTITY)),
            sky_fade: (self.sky.as_ref().and(self.sky_fade.as_ref()))
                .map(|m| (Instance::new(m.clone(), Mat4::IDENTITY), Vec3::from(background))),
            lines: Vec::new(),
            boxes: Vec::new(),
            time: self.elapsed,
            // (No area: the game's shaders read no wind, weather or
            // module clock of one; noon of a new module's day.)
            environment: Default::default(),
            // (The area light's on the ground, with the Shadow switch on,
            // laid as the toolset's model viewer lays them: as far up the
            // picture as the fog lets them, else all the way.)
            shadows: ground.is_some().then(|| mg_render::SunShadows {
                opacity: GROUND_SHADOW_OPACITY,
                fade_limit: self.lighting.fog.map_or(10_000.0, |f| f.end),
            }),
            light_shadows: None,
            // (No light casts a creature's shadow here: `light_shadows`.)
            light_shadows_by_day: false,
            outlines: Vec::new(),
            line_shapes: Vec::new(),
            fills: Vec::new(),
        }
    }

    /// Bounds of everything visible, as of the last step: of the meshes'
    /// vertices where they are drawn (a skin's follow its bones, which its
    /// node's own box does not: a dragon's reached twice its height).
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in self.posed(false).iter().flat_map(|m| &m.positions).filter(|p| p.is_finite()) {
            min = min.min(*p);
            max = max.max(*p);
        }
        (min.x <= max.x).then_some((min, max))
    }

    /// Where what is framed is (as of the last step), as the toolset frames
    /// a preview: the drawn meshes' vertices; where no mesh is drawn, the
    /// particles (an effect made of particles alone); where neither, the
    /// meshes the renderer skips and the walkmeshes (a walkmesh opened
    /// alone). A torch-bearer is framed on himself, not on his torch's
    /// smoke.
    pub fn shown_points(&self) -> Vec<Vec3> {
        let mut out: Vec<Vec3> = self.posed(false).into_iter().flat_map(|m| m.positions).collect();
        if out.is_empty() {
            let scene = self.scene(Mat4::IDENTITY);
            out.extend(scene.particles.iter().flat_map(|b| &b.vertices).map(|v| Vec3::from(v.pos)));
        }
        if out.is_empty() {
            out = self
                .posed(true)
                .into_iter()
                .chain(self.posed_walkmeshes())
                .flat_map(|m| m.positions)
                .collect();
        }
        out.retain(|p| p.is_finite());
        out
    }

    /// Bounds of [`Stage::shown_points`].
    pub fn bounds_with_particles(&self) -> Option<(Vec3, Vec3)> {
        self.shown_points().into_iter().fold(None, |b, p| match b {
            Some((min, max)) => Some((min.min(p), max.max(p))),
            None => Some((p, p)),
        })
    }

    /// Whether anything moves without input: animations playing, live
    /// particles, swinging dangly meshes.
    pub fn animating(&self) -> bool {
        self.figures.iter().any(|f| f.swing.swung())
            || self.actors.iter().any(|a| {
                (a.player.playing() && a.current.is_some())
                    || a.particles_live()
                    || a.dangly_moving()
            })
    }

    /// Whether any actor plays (not paused): what moves by the clock moves.
    pub fn playing(&self) -> bool {
        self.actors.iter().any(|a| a.player.playing())
    }

    /// Picks up changed models from the library (after an edit, a file
    /// changed on disk or a layer added): actors whose model changed get
    /// the new one, keeping what they play; every actor's animations are
    /// looked up again (a supermodel may have changed). Returns how many
    /// actors changed model.
    pub fn reload(&mut self, lib: &Library) -> usize {
        let mut changed = 0;
        for i in 0..self.actors.len() {
            if self.actors[i].figure.is_some() {
                continue;
            }
            let name = self.actors[i].name.clone();
            let Some(model) = lib.model(&name) else { continue };
            let follows = !self.actors[i].animations.0.is_empty()
                || matches!(self.actors[i].placement, Placement::World(_));
            let animations = if follows {
                Animations(anim::animations(&model, &|n| lib.model(n)))
            } else {
                Animations::default()
            };
            if *model != *self.actors[i].model.model {
                let gm = Arc::new(GpuModel::new(&self.gpu, model));
                self.actors[i].replace_model(gm, animations);
                changed += 1;
            } else {
                self.actors[i].animations = animations;
            }
        }
        // A preview whose models changed is composed again, its actors
        // given the new models (what it plays kept).
        for f in 0..self.figures.len() {
            let fig = &self.figures[f];
            let stale = fig.loaded.iter().any(|(name, was)| {
                lib.model(name).is_some_and(|m| !Arc::ptr_eq(&m, was) && *m != **was)
            });
            if !stale {
                continue;
            }
            let Some((composed, loaded)) = Figure::compose(&self.gpu, lib, &fig.preview) else {
                continue;
            };
            // (Another number of models: the old look stays until it is
            // shown again.)
            if composed.models().count() != fig.actors.len() {
                continue;
            }
            for (k, (gm, id)) in composed.models().zip(&fig.actors).enumerate() {
                let animations = match k {
                    0 => Animations(anim::animations(&gm.model, &|n| lib.model(n))),
                    _ => Animations::default(),
                };
                if let Some(a) = self.actors.get_mut(id.0) {
                    a.replace_model(gm.clone(), animations);
                }
            }
            let fig = &mut self.figures[f];
            (fig.composed, fig.loaded) = (Arc::new(composed), loaded);
            (fig.drawn, fig.blend, fig.last) = (None, None, None);
            changed += fig.actors.len();
        }
        self.chunk_models.clear();
        if changed > 0 {
            self.rest_box = None;
        }
        changed
    }

    /// Replaces an actor's model with one not found by name (a file whose
    /// name is not a resource name), keeping what it plays.
    pub fn replace_model(&mut self, lib: &Library, id: ActorId, model: Arc<Model>) {
        let animations = Animations(anim::animations(&model, &|n| lib.model(n)));
        let gm = Arc::new(GpuModel::new(&self.gpu, model));
        if let Some(a) = self.actors.get_mut(id.0) {
            a.replace_model(gm, animations);
        }
    }

    /// Steps from the start to `time` in fixed steps of `1 / fps` seconds
    /// (for headless renders: the same request gives the same frame).
    pub fn settle(&mut self, lib: &Library, time: f32, fps: f32) {
        let dt = 1.0 / fps.max(1.0);
        // A zero step first, so poses exist at time 0.
        self.step(lib, 0.0);
        let steps = (time / dt).round() as usize;
        for _ in 0..steps {
            self.step(lib, dt);
        }
    }

    /// Every actor's mesh states, for callers that pose meshes themselves
    /// (overlays, picking).
    pub fn mesh_states(&self) -> impl Iterator<Item = (&Actor, &MeshState)> {
        self.actors.iter().map(|a| (a, a.state.as_ref()))
    }
}

/// Adds a body part's fallback textures ([`textures::part_fallbacks`]) to
/// a look, under what it already replaces.
pub(crate) fn part_textures(look: &mut Look, lib: &Library, name: &str, model: &Model) {
    let fallbacks = textures::part_fallbacks(lib.resman(), model, name);
    if fallbacks.is_empty() {
        return;
    }
    let mut map = look.textures.as_deref().cloned().unwrap_or_default();
    for (from, to) in fallbacks {
        map.entry(from).or_insert(to);
    }
    look.textures = Some(Arc::new(map));
}

/// The lights an actor carries besides its model's light nodes: a
/// placeable's light, and its effects' (its items' Light property), at the
/// nodes of `pose` placed by `world`.
fn carried_lights(
    a: &Actor,
    pose: &[Mat4],
    world: Mat4,
    main_light: &dyn Fn(usize) -> Option<Vec3>,
) -> Vec<PointLight> {
    let mut lights: Vec<PointLight> = (a.carried.iter())
        .map(|&(offset, color, radius)| {
            PointLight::new(world.transform_point3(offset), color, radius, false, 4)
        })
        .collect();
    for e in &a.effect_lamps {
        let node = e.node.and_then(|n| pose.get(n)).map_or(Vec3::ZERO, |m| m.w_axis.truncate());
        let at = world * Mat4::from_translation(node + e.offset);
        lights.extend(e.lamp.placed(at, main_light));
    }
    lights
}

/// The lights of a preview's effects on its base `model` ([`EffectLamp`]):
/// each effect model's light nodes as its animation leaves them at its end
/// (`fx_light_clr`'s `Yello_20m` keys the radius up to 13.3 m), casting
/// shadows as the effect says. An effect whose model or animation is
/// missing gives none.
fn effect_lamps(lib: &Library, model: &Model, effects: &[EffectLight]) -> Vec<EffectLamp> {
    let mut out = Vec::new();
    for e in effects {
        let Some(m) = lib.model(&e.model) else { continue };
        let Some(a) = m.animation(&e.animation) else { continue };
        let node = e
            .attach
            .as_deref()
            .and_then(|name| model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name)));
        let rest = anim::compose(&m, &anim::rest_locals(&m));
        for lamp in anim::lamps_layers(&m, &[a], a.length, &rest) {
            let lamp = anim::Lamp { shadow: e.shadows, ..lamp };
            out.push(EffectLamp { node, offset: e.offset, lamp });
        }
    }
    out
}
