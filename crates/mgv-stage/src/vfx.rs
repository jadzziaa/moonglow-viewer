//! Visual effects: `visualeffects.2da` rows attached to an actor's hooks,
//! playing as the game plays them (the plan's §4.4).
//!
//! The rows, the hooks, the ground model's size and what each model plays
//! are the toolset's (`mg_preview::vfx`), as the game client showed them:
//! a row names a model per hook (head, impact, ground), found by the
//! target's kind (a creature's `head` and `impact` and its origin, a
//! placeable's `_head_hit`, `_impact` and `_ground`, a door's `hhit`,
//! `impc` and `grnd`); a model whose hook its target lacks is not drawn.
//! The stage hangs each model on its hook and plays it.

use mg_mdl::{Classification, Model};
use mgv_library::Library;

use crate::{ActorId, Animations, Placement, PlayMode, Stage, StageError};
pub use mg_preview::vfx::{CESSATION, Hook, Kind, OBJECT_SIZE, ProgFx, Target, VisualEffect};

/// Every row of `visualeffects.2da` with a model.
pub fn table(lib: &Library) -> Vec<VisualEffect> {
    mg_preview::vfx::table(lib.game())
}

/// One row.
pub fn row(lib: &Library, row: u32) -> Option<VisualEffect> {
    mg_preview::vfx::row(lib.game(), row)
}

/// A row of `progfx.2da`.
pub fn progfx(lib: &Library, row: u32) -> Option<ProgFx> {
    mg_preview::vfx::progfx(lib.game(), row)
}

/// The size category of a creature's appearance row ([`OBJECT_SIZE`],
/// medium, when it gives none).
pub fn size_of(lib: &Library, appearance: u32) -> u32 {
    mg_preview::vfx::size_of(lib.game(), appearance).unwrap_or(OBJECT_SIZE)
}

/// What an effect hangs on when a model is shown alone, with no blueprint
/// to say: a door by its classification, a creature by the animations it
/// stands and walks in (as [`crate::subject::front`] tells one), any other
/// a placeable.
pub fn target_of(model: &Model, animations: &Animations) -> Target {
    let creature =
        ["walk", "cwalkf", "pause1", "cpause1"].iter().any(|n| animations.find(n).is_some());
    match model.classification {
        Classification::Door => Target::Door,
        _ if creature => Target::Creature,
        _ => Target::Placeable,
    }
}

/// The `Type_FD` letter of a kind, as the table writes it.
pub fn kind_letter(kind: Kind) -> char {
    match kind {
        Kind::Instant => 'F',
        Kind::Duration => 'D',
        Kind::Projectile => 'P',
        Kind::Beam => 'B',
    }
}

/// What applying an effect added.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub effect: VisualEffect,
    pub actors: Vec<ActorId>,
    /// Models the row names that could not be loaded.
    pub missing: Vec<String>,
}

/// Attaches an effect's models to a target actor, `target` what it is, and
/// starts them. `size`: the target's `appearance.2da` `SIZECATEGORY`
/// ([`OBJECT_SIZE`] for objects). A model whose hook the target lacks is
/// not drawn, as in the game.
pub fn apply(
    stage: &mut Stage,
    lib: &Library,
    on: ActorId,
    target: Target,
    effect: &VisualEffect,
    size: u32,
) -> Result<Applied, StageError> {
    let target_model = stage
        .actor(on)
        .map(|a| a.model.model.clone())
        .ok_or_else(|| StageError::NotShown("no target".into()))?;
    let mut actors = Vec::new();
    let mut missing = Vec::new();
    for (hook, name) in effect.models(size) {
        let Some(node) = mg_preview::vfx::hook_node(&target_model, target, hook) else { continue };
        let Some(m) = lib.model(name) else {
            missing.push(name.to_string());
            continue;
        };
        let placement =
            Placement::On { parent: on, node, scale: 1.0, follow: effect.follows(hook) };
        let mut actor = stage.actor_for(lib, name, m.clone(), placement);
        let has = |n: &str| actor.animations.find(n).is_some();
        let plays = mg_preview::vfx::sequence(&has, effect.kind, false);
        let lasts = mg_preview::vfx::lasts(&has, effect.kind, false);
        let mode = |m: &mg_preview::play::Mode| match m {
            mg_preview::play::Mode::Loop => PlayMode::Loop,
            mg_preview::play::Mode::Once(_) => PlayMode::Once,
        };
        match plays.split_first() {
            Some((first, rest)) => {
                actor.player.play(Some(&first.animation), mode(&first.mode));
                for p in rest {
                    actor.player.queue.push_back((p.animation.clone(), mode(&p.mode)));
                }
            }
            None => actor.player.play(None, PlayMode::Loop),
        }
        // One that does not last is gone as it ends, as the game removes it
        // (at once where it has nothing to play).
        if !lasts {
            actor.vanishes = true;
            actor.visible = !plays.is_empty();
        }
        actors.push(stage.add(actor));
    }
    Ok(Applied { effect: effect.clone(), actors, missing })
}

/// Ends an effect: its models play `cessation` once where they have one,
/// and the others disappear.
pub fn remove(stage: &mut Stage, applied: &Applied) {
    for &id in &applied.actors {
        let Some(a) = stage.actor_mut(id) else { continue };
        if a.animations.find(CESSATION).is_some() {
            a.player.play(Some(CESSATION), PlayMode::Once);
        } else {
            a.visible = false;
        }
    }
}

/// Whether an actor's animations include an effect sequence (for tests and
/// the inspector).
pub fn is_effect(animations: &Animations) -> bool {
    ["impact", "duration", "cessation"].iter().any(|n| animations.find(n).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_alone_is_hooked_by_what_it_looks_like() {
        let node = |n: &str| mg_mdl::Node::new(n, mg_mdl::NodeKind::Dummy);
        let model = |name: &str, classification| Model {
            name: name.into(),
            classification,
            nodes: vec![node(name)],
            ..Default::default()
        };
        let door = model("t_door09", Classification::Door);
        assert_eq!(target_of(&door, &Animations::default()), Target::Door);
        let chest = model("plc_a01", Classification::Character);
        assert_eq!(target_of(&chest, &Animations::default()), Target::Placeable);
        let pause = mg_mdl::Animation { name: "cpause1".into(), ..Default::default() };
        let rat = Model { animations: vec![pause], ..chest.clone() };
        let standing = Animations(vec![("cpause1".into(), std::sync::Arc::new(rat))]);
        assert_eq!(target_of(&chest, &standing), Target::Creature);
    }
}
