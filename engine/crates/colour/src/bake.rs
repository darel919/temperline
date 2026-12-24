// SPDX-License-Identifier: AGPL-3.0-only

use crate::oklab;
use crate::spaces::{self, Triple};
use crate::tone::ToneMath;
use crate::values::ColourValues;
use crate::vec2::Vec2;

pub fn transform(input: Triple, values: &ColourValues) -> Triple {
    let rgb = spaces::ycbcr_to_rgb(input);
    let linear = linear_rgb(rgb);
    let balanced = apply_balance(linear, ToneMath::displayed(input[0]), values);
    let encoded = gamma_rgb(balanced);
    let toned = ToneMath::tone(
        spaces::luma(encoded),
        values.black,
        values.white,
        values.gamma,
        values.contrast,
    );
    let scaled = ToneMath::scale_luma(encoded, toned);
    let saturated = apply_colour(scaled, values.colour);
    spaces::rgb_to_ycbcr(soft_clip(saturated))
}

fn linear_rgb(rgb: Triple) -> Triple {
    rgb.map(spaces::to_linear)
}

fn gamma_rgb(rgb: Triple) -> Triple {
    rgb.map(spaces::to_gamma)
}

fn soft_clip(rgb: Triple) -> Triple {
    rgb.map(ToneMath::soft_clip)
}

fn zone_weights(luma: f32) -> Triple {
    let shadow = (1.0 - 2.0 * luma).max(0.0);
    let highlight = (2.0 * luma - 1.0).max(0.0);
    let mid = (1.0 - shadow - highlight).max(0.0);
    [shadow, mid, highlight]
}

fn apply_balance(linear: Triple, luma: f32, values: &ColourValues) -> Triple {
    let weights = zone_weights(luma);
    let shadow = zone_gain(values.shadow_tint, weights[0]);
    let mid = zone_gain(values.mid_tint, weights[1]);
    let highlight = zone_gain(values.highlight_tint, weights[2]);
    let combined: Triple = std::array::from_fn(|i| 1.0 + shadow[i] + mid[i] + highlight[i]);
    std::array::from_fn(|i| linear[i] * combined[i])
}

fn zone_gain(tint: Vec2, weight: f32) -> Triple {
    gains(tint).map(|gain| (gain - 1.0) * weight)
}

fn gains(tint: Vec2) -> Triple {
    if tint.magnitude() <= 0.0 {
        return [1.0; 3];
    }
    let neutral = 128.0 / 255.0;
    let cast = spaces::ycbcr_to_rgb([0.5, neutral + tint.x, neutral + tint.y]);
    let cast_linear = linear_rgb(cast);
    let mean = ((cast_linear[0] + cast_linear[1] + cast_linear[2]) / 3.0).max(0.0001);
    cast_linear.map(|channel| (mean / channel.max(0.0001)).clamp(0.35, 2.8))
}

fn apply_colour(rgb: Triple, scale: f32) -> Triple {
    if (scale - 1.0).abs() <= 0.0001 {
        return rgb;
    }
    let linear = linear_rgb(rgb.map(|channel| channel.max(0.0)));
    let mut lab = oklab::from_linear_rgb(linear);
    lab[1] *= scale;
    lab[2] *= scale;
    gamma_rgb(oklab::to_linear_rgb(lab))
}
