// SPDX-License-Identifier: AGPL-3.0-only

use crate::spaces::{Triple, luma};

const PIVOT: f32 = 0.5;
const HEADROOM: f32 = 0.05;

pub struct ToneMath;

impl ToneMath {
    pub fn tone(luma: f32, black: f32, white: f32, gamma: f32, contrast: f32) -> f32 {
        let offset = Self::offset_luma(luma, black, white);
        let curved = PIVOT * (offset.max(0.0) / PIVOT).powf(gamma.max(0.01));
        let strength = (contrast - 1.0).clamp(0.0, 0.5);
        curved + (Self::smoothstep(curved) - curved) * strength
    }

    pub fn displayed(level: f32) -> f32 {
        ((level * 255.0 - 16.0) / 219.0).clamp(0.0, 1.0)
    }

    pub fn offset_luma(luma: f32, black: f32, white: f32) -> f32 {
        luma + (black + (white - black) * luma) / 255.0
    }

    pub fn smoothstep(value: f32) -> f32 {
        let x = value.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    pub fn scale_luma(rgb: Triple, to: f32) -> Triple {
        let current = luma(rgb);
        if current > 0.0001 {
            let factor = to / current;
            rgb.map(|channel| channel * factor)
        } else {
            [to.max(0.0); 3]
        }
    }

    pub fn soft_clip(value: f32) -> f32 {
        if value < 0.0 {
            return -HEADROOM * (1.0 - (value / HEADROOM).exp());
        }
        if value > 1.0 {
            return 1.0 + HEADROOM * (1.0 - (-(value - 1.0) / HEADROOM).exp());
        }
        value
    }
}
