// SPDX-License-Identifier: AGPL-3.0-only

use super::{ColourDecider, GREEN_AXIS};
use crate::scene::SceneKind;
use crate::statistics::ShotStatistics;
use crate::values::ColourValues;
use crate::vec2::Vec2;

const BLACK_DOWN: f32 = 14.0;
const WHITE_UP: f32 = 22.0;
const GAMMA_RANGE: (f32, f32) = (0.85, 1.12);
const CONTRAST_RANGE: (f32, f32) = (1.0, 1.12);
const COLOUR_RANGE: (f32, f32) = (1.0, 1.5);
pub(super) const TINT_LIMIT: f32 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Protection {
    None,
    WarmScene,
    Night,
    UniformScene,
    Monochrome,
    NightShot,
    Unsure,
}

impl Protection {
    pub(super) fn from_statistics(statistics: &ShotStatistics) -> Self {
        if statistics.is_night_shot {
            Self::NightShot
        } else if statistics.is_monochrome {
            Self::Monochrome
        } else {
            Self::from_scene(statistics.scene_kind)
        }
    }

    pub(super) fn allows_cast_correction(self) -> bool {
        !matches!(
            self,
            Self::UniformScene | Self::Monochrome | Self::NightShot
        )
    }

    pub(super) fn allows_camera_warmth(self) -> bool {
        matches!(self, Self::None | Self::Unsure)
    }

    pub(super) fn drift(self, delta: Vec2) -> Vec2 {
        match self {
            Self::WarmScene => green_only(delta),
            Self::Unsure => delta * 0.5,
            Self::None | Self::Night => delta,
            Self::UniformScene | Self::Monochrome | Self::NightShot => Vec2::ZERO,
        }
    }

    fn from_scene(scene: SceneKind) -> Self {
        match scene {
            SceneKind::Sunset
            | SceneKind::Candlelight
            | SceneKind::Stage
            | SceneKind::Neon
            | SceneKind::Fireworks => Self::WarmScene,
            SceneKind::Night => Self::Night,
            SceneKind::Snow | SceneKind::Fog | SceneKind::Water | SceneKind::Forest => {
                Self::UniformScene
            }
            SceneKind::Monochrome => Self::Monochrome,
            SceneKind::NightShot => Self::NightShot,
            SceneKind::Unsure => Self::Unsure,
            SceneKind::Daylight | SceneKind::Indoor | SceneKind::Portrait => Self::None,
        }
    }
}

pub(super) fn apply_protection(values: &mut ColourValues, statistics: &ShotStatistics) {
    match Protection::from_statistics(statistics) {
        Protection::None => {}
        Protection::WarmScene => apply_warm_scene(values),
        Protection::Night => apply_night(values),
        Protection::UniformScene => remove_tints(values),
        Protection::Monochrome => apply_no_colour(values),
        Protection::NightShot => apply_night_shot(values),
        Protection::Unsure => apply_unsure(values),
    }
    if statistics.face_count > 0 {
        values.colour = 1.0 + (values.colour - 1.0) * 0.9;
    }
}

fn green_only(tint: Vec2) -> Vec2 {
    GREEN_AXIS * tint.dot(GREEN_AXIS)
}

fn apply_warm_scene(values: &mut ColourValues) {
    values.shadow_tint = green_only(values.shadow_tint);
    values.mid_tint = green_only(values.mid_tint);
    values.highlight_tint = green_only(values.highlight_tint);
    values.white = 0.0;
    values.gamma = 1.0;
    values.contrast = 1.0 + (values.contrast - 1.0) * 0.5;
    values.colour = 1.0 + (values.colour - 1.0) * 0.5;
}

fn apply_night(values: &mut ColourValues) {
    values.gamma = 1.0 + (values.gamma - 1.0) * 0.25;
    values.white = 0.0;
    values.colour = 1.0 + (values.colour - 1.0) * 0.5;
}

fn remove_tints(values: &mut ColourValues) {
    values.shadow_tint = Vec2::ZERO;
    values.mid_tint = Vec2::ZERO;
    values.highlight_tint = Vec2::ZERO;
}

fn apply_no_colour(values: &mut ColourValues) {
    remove_tints(values);
    values.colour = 1.0;
}

fn apply_night_shot(values: &mut ColourValues) {
    apply_no_colour(values);
    values.black = 0.0;
    values.white = 0.0;
    values.gamma = 1.0;
    values.contrast = values.contrast.max(1.03);
}

fn apply_unsure(values: &mut ColourValues) {
    values.black *= 0.5;
    values.white *= 0.5;
    values.gamma = 1.0 + (values.gamma - 1.0) * 0.5;
    values.shadow_tint = values.shadow_tint * 0.5;
    values.mid_tint = values.mid_tint * 0.5;
    values.highlight_tint = values.highlight_tint * 0.5;
}

pub(super) fn clamped(values: ColourValues) -> ColourValues {
    ColourValues {
        black: finite(values.black, 0.0).clamp(-BLACK_DOWN, 0.0),
        white: finite(values.white, 0.0).clamp(0.0, WHITE_UP),
        gamma: finite(values.gamma, 1.0).clamp(GAMMA_RANGE.0, GAMMA_RANGE.1),
        contrast: finite(values.contrast, 1.0).clamp(CONTRAST_RANGE.0, CONTRAST_RANGE.1),
        colour: finite(values.colour, 1.0).clamp(COLOUR_RANGE.0, COLOUR_RANGE.1),
        shadow_tint: values.shadow_tint.clamp_magnitude(TINT_LIMIT),
        mid_tint: values.mid_tint.clamp_magnitude(TINT_LIMIT),
        highlight_tint: values.highlight_tint.clamp_magnitude(TINT_LIMIT),
    }
}

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

impl ColourDecider {
    pub fn within_limits(values: &ColourValues) -> bool {
        let tolerance = TINT_LIMIT + 1e-5;
        values.black >= -BLACK_DOWN
            && values.black <= 0.0
            && values.white >= 0.0
            && values.white <= WHITE_UP
            && (GAMMA_RANGE.0..=GAMMA_RANGE.1).contains(&values.gamma)
            && (CONTRAST_RANGE.0..=CONTRAST_RANGE.1).contains(&values.contrast)
            && (COLOUR_RANGE.0..=COLOUR_RANGE.1).contains(&values.colour)
            && values.shadow_tint.magnitude() <= tolerance
            && values.mid_tint.magnitude() <= tolerance
            && values.highlight_tint.magnitude() <= tolerance
    }
}
