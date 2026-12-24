// SPDX-License-Identifier: AGPL-3.0-only

use crate::vec2::Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColourValues {
    pub black: f32,
    pub white: f32,
    pub gamma: f32,
    pub contrast: f32,
    pub colour: f32,
    pub shadow_tint: Vec2,
    pub mid_tint: Vec2,
    pub highlight_tint: Vec2,
}

impl Default for ColourValues {
    fn default() -> Self {
        Self {
            black: 0.0,
            white: 0.0,
            gamma: 1.0,
            contrast: 1.0,
            colour: 1.0,
            shadow_tint: Vec2::ZERO,
            mid_tint: Vec2::ZERO,
            highlight_tint: Vec2::ZERO,
        }
    }
}

impl ColourValues {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    pub fn scaled(&self, amount: f32) -> Self {
        Self {
            black: self.black * amount,
            white: self.white * amount,
            gamma: 1.0 + (self.gamma - 1.0) * amount,
            contrast: 1.0 + (self.contrast - 1.0) * amount,
            colour: 1.0 + (self.colour - 1.0) * amount,
            shadow_tint: self.shadow_tint * amount,
            mid_tint: self.mid_tint * amount,
            highlight_tint: self.highlight_tint * amount,
        }
    }

    pub fn blended(&self, other: &Self, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        Self {
            black: mix(self.black, other.black, t),
            white: mix(self.white, other.white, t),
            gamma: mix(self.gamma, other.gamma, t),
            contrast: mix(self.contrast, other.contrast, t),
            colour: mix(self.colour, other.colour, t),
            shadow_tint: mix_vec(self.shadow_tint, other.shadow_tint, t),
            mid_tint: mix_vec(self.mid_tint, other.mid_tint, t),
            highlight_tint: mix_vec(self.highlight_tint, other.highlight_tint, t),
        }
    }

    pub(crate) fn is_close_to(&self, other: &Self) -> bool {
        let close_level = |a: f32, b: f32| (a - b).abs() < 0.5;
        let close_scalar = |a: f32, b: f32| (a - b).abs() < 0.003;
        let close_tint = |a: Vec2, b: Vec2| {
            let delta = a - b;
            delta.x.abs() < 0.001 && delta.y.abs() < 0.001
        };
        close_level(self.black, other.black)
            && close_level(self.white, other.white)
            && close_scalar(self.gamma, other.gamma)
            && close_scalar(self.contrast, other.contrast)
            && close_scalar(self.colour, other.colour)
            && close_tint(self.shadow_tint, other.shadow_tint)
            && close_tint(self.mid_tint, other.mid_tint)
            && close_tint(self.highlight_tint, other.highlight_tint)
    }
}

fn mix(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn mix_vec(from: Vec2, to: Vec2, t: f32) -> Vec2 {
    from + (to - from) * t
}
