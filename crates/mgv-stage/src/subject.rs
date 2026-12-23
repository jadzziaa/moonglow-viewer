//! Putting what was opened on the stage: a model, a walkmesh, or a
//! blueprint assembled as the game shows it; and what it plays.

use std::sync::Arc;

use glam::Mat4;
use mg_core::{ResRef, ResType};
use mg_gff::Gff;
use mg_mdl::walkmesh::{Walkmesh, WalkmeshKind};
use mg_mdl::{Classification, Model};
use mg_preview::play::{Mode, Play};
use mg_resman::ResKey;
use mgv_library::{Kind, Library, Opened};

use crate::vfx::Target;
use crate::{ActorId, Animations, Placement, Stage, StageError, posed};

/// What [`show`] put on the stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub base: ActorId,
    pub parts: Vec<ActorId>,
    /// Models a blueprint names that could not be loaded.
    pub missing: Vec<String>,
    /// Its size for visual effects (`appearance.2da` `SIZECATEGORY`: a
    /// creature's; 3, medium, for the rest): which ground model an
    /// effect's row gives it ([`crate::vfx::VisualEffect::root_for`]).
    pub size: u32,
    /// What its effects hang on, for their hooks: a blueprint's kind, or
    /// for a model alone what it looks like ([`crate::vfx::target_of`]).
    pub target: crate::vfx::Target,
}

impl Shown {
    /// Loop the requested animation on the base actor before stepping the
    /// stage. With no request, keep the subject's default sequence.
    pub fn play_animation(&self, stage: &mut Stage, animation: Option<&str>) -> Result<(), String> {
        let Some(name) = animation else { return Ok(()) };
        let actor = stage.actor_mut(self.base).ok_or("no base actor")?;
        if actor.animations.find(name).is_none() {
            let names: Vec<&str> = actor.animations.names().collect();
            return Err(format!("no animation {name} (it has: {})", names.join(", ")));
        }
        actor.player.play(Some(name), crate::PlayMode::Loop);
        Ok(())
    }
}

/// What a model plays when shown on its own: what the game plays for its
/// kind of model (the toolset's `notes_models.md` C1), looped. An effect's
/// model alone is one fired at a location, as the toolset's area scene
/// plays it ([`mg_preview::vfx::sequence`]): its `impact` once, held at its
/// end; with none, its `duration` (or the first it has of `conjure01`,
/// `cast01`, `travel01`, `default`) looped.
pub fn default_sequence(model: &Model, anims: &Animations) -> Vec<Play> {
    let has = |n: &str| anims.find(n).is_some();
    let first = |names: &[&str]| {
        names.iter().find(|n| has(n)).map(|n| Play::new(*n, Mode::Loop)).into_iter().collect()
    };
    match model.classification {
        Classification::Effect => {
            use mg_preview::vfx::{Applied, Kind};
            crate::vfx::sequence(&has, Kind::Duration, Applied::AtLocation)
        }
        Classification::Character => first(&["pause1", "cpause1", "default", "on", "open"]),
        Classification::Tile => first(&["tiledefault", "day", "default"]),
        Classification::Door => first(&["closed", "default"]),
        Classification::Other => first(&["default", "pause1", "cpause1"]),
    }
}

/// Starts an actor's default animations.
pub fn play_default(stage: &mut Stage, id: ActorId) {
    let Some(a) = stage.actor_mut(id) else { return };
    let plays = default_sequence(&a.model.model.clone(), &a.animations);
    a.player.sequence(plays);
}

/// Puts what was opened on the (cleared) stage and starts its default
/// animation.
pub fn show(stage: &mut Stage, lib: &Library, opened: &Opened) -> Result<Shown, StageError> {
    let shown = show_kind(stage, lib, opened)?;
    // Which way it faces, for the camera's views.
    let restype = opened.key.map(|k| k.restype);
    stage.front = match (opened.kind, restype) {
        (Kind::Material, _) | (Kind::Blueprint, Some(ResType::UTC | ResType::UTI)) => FACING_Y,
        _ => stage.actor(shown.base).map_or(FACING_Y, |a| front(&a.model.model, &a.animations)),
    };
    Ok(shown)
}

/// The yaw of +Y (radians around Z from +X): where creatures face.
pub const FACING_Y: f32 = std::f32::consts::FRAC_PI_2;

/// Which way a model faces, as a yaw (radians around Z from +X), for the
/// camera's views: +Y for creatures (models that walk or stand idle, by
/// their own animations or their supermodels'), tiles and effects; −Y for
/// the others: the game's placeables face −Y (armoires' doors, chests'
/// locks, chairs' and thrones' seats, a mirror's glass), though a model's
/// +Y points along its object's facing in the game. Use points do not tell:
/// a standing mirror's is behind its glass.
pub fn front(model: &Model, animations: &Animations) -> f32 {
    let creature =
        ["walk", "cwalkf", "pause1", "cpause1"].iter().any(|n| animations.find(n).is_some());
    match model.classification {
        _ if creature => FACING_Y,
        Classification::Tile | Classification::Effect => FACING_Y,
        _ => -FACING_Y,
    }
}

/// A model shown alone: no parts, nothing missing, medium.
fn alone(base: ActorId, target: Target) -> Shown {
    Shown { base, parts: Vec::new(), missing: Vec::new(), size: crate::vfx::OBJECT_SIZE, target }
}

fn show_kind(stage: &mut Stage, lib: &Library, opened: &Opened) -> Result<Shown, StageError> {
    stage.clear();
    match opened.kind {
        Kind::Model => {
            let model = Model::read(&opened.data)
                .map_err(|e| StageError::Unreadable(format!("{}: {e}", opened.name())))?;
            let model = Arc::new(model);
            let mut actor = stage.actor_for(
                lib,
                &opened.name(),
                model.clone(),
                Placement::World(Mat4::IDENTITY),
            );
            // A body part whose texture names nothing: its own name's.
            crate::part_textures(&mut actor.look, lib, &opened.name(), &model);
            let target = crate::vfx::target_of(&model, &actor.animations);
            let base = stage.add(actor);
            play_default(stage, base);
            // Its walkmesh, for the overlay.
            if let Some((_, w)) = posed::walkmesh_for(lib, &opened.name()) {
                stage.walkmeshes.push(posed::Walkmesh::new(&opened.name(), w, Some(base)));
            }
            Ok(alone(base, target))
        }
        Kind::Walkmesh => {
            // On the model it belongs to (same name), else alone.
            let ext = opened
                .key
                .and_then(|k| k.restype.extension())
                .or_else(|| opened.path.as_deref()?.extension()?.to_str())
                .unwrap_or("wok");
            let kind = WalkmeshKind::from_extension(ext).unwrap_or(WalkmeshKind::Tile);
            let walkmesh = Walkmesh::read(&opened.data, kind)
                .map_err(|e| StageError::Unreadable(format!("{}: {e}", opened.name())))?;
            let model = lib.model(&opened.name()).unwrap_or_else(|| {
                // Nothing to draw: a bare root for the view to hold on to.
                Arc::new(Model {
                    name: opened.name(),
                    nodes: vec![mg_mdl::Node::new(&opened.name(), mg_mdl::NodeKind::Dummy)],
                    ..Default::default()
                })
            });
            let actor =
                stage.actor_for(lib, &opened.name(), model, Placement::World(Mat4::IDENTITY));
            let target = crate::vfx::target_of(&actor.model.model, &actor.animations);
            let base = stage.add(actor);
            play_default(stage, base);
            stage.walkmeshes.push(posed::Walkmesh::new(&opened.name(), walkmesh, Some(base)));
            Ok(alone(base, target))
        }
        Kind::Blueprint => {
            let key = opened
                .key
                .ok_or_else(|| StageError::NotShown("a blueprint without a type".into()))?;
            let preview = blueprint_preview(lib, key.restype, &opened.name(), &opened.data)?;
            let added = stage.add_preview(lib, &preview, Mat4::IDENTITY)?;
            if preview.idle.is_none() {
                play_default(stage, added.base);
            }
            let target = match key.restype {
                ResType::UTC => Target::Creature,
                ResType::UTD => Target::Door,
                ResType::UTP => Target::Placeable,
                _ => stage.actor(added.base).map_or(Target::Placeable, |a| {
                    crate::vfx::target_of(&a.model.model, &a.animations)
                }),
            };
            let size = preview.size.unwrap_or(crate::vfx::OBJECT_SIZE);
            Ok(Shown { base: added.base, parts: added.parts, missing: added.missing, size, target })
        }
        Kind::Material => {
            // On a sphere: a mesh whose texture is the material's name finds
            // the MTR as the game does.
            let name = opened.name();
            let mtr = mg_image::mtr::Mtr::parse(&opened.data);
            let sphere = material_sphere(&name, &mtr);
            let actor =
                stage.actor_for(lib, &name, Arc::new(sphere), Placement::World(Mat4::IDENTITY));
            let base = stage.add(actor);
            Ok(alone(base, Target::Placeable))
        }
        k => Err(StageError::NotShown(format!("{k:?}"))),
    }
}

/// What a blueprint (UTC, UTI, UTP or UTD; `name` for errors) looks
/// like: the toolset's preview of it.
pub fn blueprint_preview(
    lib: &Library,
    restype: ResType,
    name: &str,
    data: &[u8],
) -> Result<mg_preview::Preview, StageError> {
    let gff = Gff::read(data).map_err(|e| StageError::Unreadable(format!("{name}: {e}")))?;
    let game = lib.game();
    let items = |r: ResRef| lib.get(&ResKey::new(r, ResType::UTI)).and_then(|d| Gff::read(&d).ok());
    match restype {
        ResType::UTC => mg_preview::creature(game, &gff.root, &items),
        ResType::UTI => mg_preview::item(game, &gff.root),
        ResType::UTP => mg_preview::placeable(game, &gff.root),
        ResType::UTD => mg_preview::door(game, &gff.root),
        t => return Err(StageError::NotShown(format!("{t:?} blueprints"))),
    }
    .map_err(|e| StageError::Unreadable(format!("{name}: {e}")))
}

/// A creature by `appearance.2da` row, without a blueprint (the toolset's
/// preview of one).
pub use mg_preview::CreatureLook;

/// What a creature of an appearance row looks like.
pub fn creature_preview(
    lib: &Library,
    look: &CreatureLook,
) -> Result<mg_preview::Preview, StageError> {
    mg_preview::creature_look(lib.game(), look)
        .map_err(|e| StageError::Unreadable(format!("appearance {}: {e}", look.appearance)))
}

/// Puts a creature of an appearance row on the (cleared) stage.
pub fn show_creature(
    stage: &mut Stage,
    lib: &Library,
    look: &CreatureLook,
) -> Result<Shown, StageError> {
    stage.clear();
    let preview = creature_preview(lib, look)?;
    let added = stage.add_preview(lib, &preview, Mat4::IDENTITY)?;
    stage.front = FACING_Y;
    let size = preview.size.unwrap_or(crate::vfx::OBJECT_SIZE);
    let target = Target::Creature;
    Ok(Shown { base: added.base, parts: added.parts, missing: added.missing, size, target })
}

/// A sphere of 1 m radius wearing a material (an MTR by name), for
/// previewing it: UVs wrap once around and pole to pole.
pub fn material_sphere(name: &str, mtr: &mg_image::mtr::Mtr) -> Model {
    use mg_mdl::{Face, Mesh, Node, NodeKind};
    const RINGS: usize = 24;
    const SEGMENTS: usize = 48;
    let mut mesh = Mesh {
        diffuse: [1.0; 3],
        ambient: [1.0; 3],
        specular: [0.0; 3],
        shininess: 1.0,
        render: true,
        shadow: true,
        textures: [Some(name.to_ascii_lowercase()), None, None, None],
        material: Some(name.to_ascii_lowercase()),
        renderhint: match mtr.renderhint {
            mg_image::mtr::RenderHint::None => None,
            mg_image::mtr::RenderHint::NormalAndSpecMapped => Some("normalandspecmapped".into()),
            mg_image::mtr::RenderHint::NormalTangents => Some("normaltangents".into()),
        },
        ..Default::default()
    };
    for r in 0..=RINGS {
        let v = r as f32 / RINGS as f32;
        let theta = v * std::f32::consts::PI;
        for s in 0..=SEGMENTS {
            let u = s as f32 / SEGMENTS as f32;
            let phi = u * std::f32::consts::TAU;
            let n = [theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()];
            mesh.vertices.push([n[0], n[1], n[2] + 1.0]);
            mesh.normals.push(n);
            mesh.uvs[0].push([u, 1.0 - v]);
            let i = mesh.source.len() as u32;
            mesh.source.push(i);
            mesh.source_uv.push(i);
        }
    }
    let at = |r: usize, s: usize| (r * (SEGMENTS + 1) + s) as u32;
    for r in 0..RINGS {
        for s in 0..SEGMENTS {
            let (a, b, c, d) = (at(r, s), at(r + 1, s), at(r + 1, s + 1), at(r, s + 1));
            mesh.faces.push(Face { vertices: [a, b, c], material: 0 });
            mesh.faces.push(Face { vertices: [a, c, d], material: 0 });
        }
    }
    let mut root = Node::new(name, NodeKind::Dummy);
    root.children = vec![1];
    let mut sphere = Node::new("sphere", NodeKind::Mesh(Box::new(mesh)));
    sphere.parent = Some(0);
    Model {
        name: name.to_string(),
        classification: mg_mdl::Classification::Other,
        animation_scale: 1.0,
        nodes: vec![root, sphere],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mg_preview::play::Then;

    fn with(classification: Classification, names: &[&str]) -> (Model, Animations) {
        let animations =
            names.iter().map(|n| mg_mdl::Animation { name: n.to_string(), ..Default::default() });
        let model = Model {
            name: "m".into(),
            classification,
            animations: animations.collect(),
            ..Default::default()
        };
        let shared = Arc::new(model.clone());
        let anims = Animations(names.iter().map(|n| (n.to_string(), shared.clone())).collect());
        (model, anims)
    }

    /// An effect alone is one fired at a location: its impact once, held;
    /// with none, its duration looped.
    #[test]
    fn an_effect_alone_is_fired() {
        let (m, a) = with(Classification::Effect, &["impact", "duration", "cessation"]);
        assert_eq!(default_sequence(&m, &a), [Play::new("impact", Mode::Once(Then::Hold))]);
        let (m, a) = with(Classification::Effect, &["duration"]);
        assert_eq!(default_sequence(&m, &a), [Play::new("duration", Mode::Loop)]);
        let (m, a) = with(Classification::Character, &["default", "cpause1"]);
        assert_eq!(default_sequence(&m, &a), [Play::new("cpause1", Mode::Loop)]);
    }
}
