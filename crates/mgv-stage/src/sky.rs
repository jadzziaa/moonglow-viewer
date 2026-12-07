//! A skybox about the stage, as the game puts one about an area: a model
//! of `skyboxes.2da` (a row's model for a time of day) drawn about the
//! camera's eye, with the horizon fade `skyfade1` in the background's
//! color. The renderer draws it ([`mg_render::Scene::sky`]); the camera
//! turns, the sky stays, so it turns in the picture as the camera does.

use mgv_library::Library;

use crate::StageError;

/// How far the camera sees with a sky on, metres: a skybox reaches about
/// 1500 m from where it stands (`sky_001`: 460 m about, 1220 m down and
/// 310 m up), past the camera's own far plane about a small model.
pub const SKY_FAR: f32 = 4000.0;

/// The horizon fade's bowl (`skyfade1`) about where the sky stands,
/// metres: its radius, and how far under the horizon it is whole (its
/// color alone), from 17 m over it; then it goes on down whole.
const FADE_RADIUS: f32 = 450.0;
const FADE_WHOLE: f32 = 22.0;

/// How far the floor under a sky reaches about an eye `height` metres
/// over it (`crate::floor`, a square): to under where the fade is whole,
/// as the eye sees it, its corners too (0.1 rad under, its corners √2 as
/// far), so the floor meets the fade's own color and leaves its gradient
/// over the horizon alone. (The fade stands as high as the
/// eye's ground or higher: `mg_render`'s `sky_place`; higher, it is
/// whole lower still, under the floor's edge.)
pub fn floor_reach(height: f32) -> f32 {
    let height = height.max(0.01);
    let whole = ((height + FADE_WHOLE) / FADE_RADIUS).atan();
    (height / (whole + 0.1).tan()).clamp(0.5, FADE_RADIUS)
}

/// The horizon fade the game draws over every skybox.
pub const FADE: &str = "skyfade1";

/// A time of day: a column of `skyboxes.2da`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Time {
    Dawn,
    #[default]
    Day,
    Dusk,
    Night,
}

impl Time {
    pub const ALL: [Time; 4] = [Time::Dawn, Time::Day, Time::Dusk, Time::Night];

    /// Its column in `skyboxes.2da`.
    pub fn column(self) -> &'static str {
        match self {
            Time::Dawn => "DAWN",
            Time::Day => "DAY",
            Time::Dusk => "DUSK",
            Time::Night => "NIGHT",
        }
    }

    /// Its name in the window.
    pub fn name(self) -> &'static str {
        match self {
            Time::Dawn => "Dawn",
            Time::Day => "Day",
            Time::Dusk => "Dusk",
            Time::Night => "Night",
        }
    }
}

/// A row of `skyboxes.2da` with a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkyRow {
    pub row: usize,
    pub label: String,
    /// Its models by [`Time::ALL`], lower case.
    pub models: [Option<String>; 4],
}

impl SkyRow {
    /// Its model for a time of day.
    pub fn model(&self, time: Time) -> Option<&str> {
        self.models[time as usize].as_deref()
    }
}

/// Every row of `skyboxes.2da` that names a model (row 0, "(None)",
/// names none).
pub fn rows(lib: &Library) -> Vec<SkyRow> {
    let Ok(t) = lib.game().table("skyboxes") else { return Vec::new() };
    (0..t.len())
        .filter_map(|row| {
            let models = Time::ALL.map(|time| {
                let v = t.get(row, time.column())?.trim();
                (!v.is_empty() && v != "****").then(|| v.to_ascii_lowercase())
            });
            models.iter().any(Option::is_some).then(|| SkyRow {
                row,
                label: t.get(row, "LABEL").unwrap_or_default().trim().to_string(),
                models,
            })
        })
        .collect()
}

/// The skybox model `name` asks for: a row of `skyboxes.2da` by its
/// number or its label (any case) at `time`, else a model by its name;
/// lower case, and one the load order has.
pub fn resolve(lib: &Library, name: &str, time: Time) -> Result<String, StageError> {
    let name = name.trim();
    let rows = rows(lib);
    let row = match name.parse::<usize>() {
        Ok(n) => Some(rows.iter().find(|r| r.row == n).ok_or_else(|| {
            StageError::Unreadable(format!("skyboxes.2da has no sky box in row {n}"))
        })?),
        Err(_) => rows.iter().find(|r| r.label.eq_ignore_ascii_case(name)),
    };
    let model = match row {
        Some(r) => r.model(time).map(str::to_string).ok_or_else(|| {
            StageError::Unreadable(format!(
                "sky box {} has no {} model",
                r.label,
                time.name().to_lowercase()
            ))
        })?,
        None => name.to_ascii_lowercase(),
    };
    match lib.model(&model) {
        Some(_) => Ok(model),
        None => Err(StageError::NoModel(model)),
    }
}
