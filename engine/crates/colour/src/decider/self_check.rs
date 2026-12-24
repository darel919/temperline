// SPDX-License-Identifier: AGPL-3.0-only

use std::f64::consts::PI;

use super::{ColourDecider, MINIMUM_ESTIMATE};
use crate::statistics::{BrightnessPercentiles, ShotStatistics};
use crate::tone::ToneMath;
use crate::values::ColourValues;
use crate::vec2::Vec2;

const NEWLY_CLIPPED_SHARE: f64 = 0.005;
const NOISE_INCREASE: f64 = 1.15;
const NOISE_MARGIN: f64 = 0.001;
const HEALTHY_COLOURFULNESS: f64 = 0.6;
const SKIN_CENTRE_DEGREES: f64 = 125.0;
const SKIN_HALF_WIDTH_DEGREES: f64 = 25.0;
const SELF_CHECK_ROUNDS: usize = 3;
const CLIP_FRACTIONS: [f64; 5] = [0.005, 0.05, 0.5, 0.95, 0.995];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelfCheckFailure {
    Clipping,
    Skin,
    Tint,
    Noise,
    Colourfulness,
}

impl ColourDecider {
    pub fn self_checked(values: ColourValues, statistics: &ShotStatistics) -> ColourValues {
        let mut candidate = values;
        for _ in 0..SELF_CHECK_ROUNDS {
            let failures = Self::self_check_failures(&candidate, statistics);
            if failures.is_empty() {
                return candidate;
            }
            candidate = halved(candidate, &failures);
        }
        if Self::self_check_failures(&candidate, statistics).is_empty() {
            candidate
        } else {
            safe_lift()
        }
    }

    pub fn self_check_failures(
        values: &ColourValues,
        statistics: &ShotStatistics,
    ) -> Vec<SelfCheckFailure> {
        let mut failures = Vec::new();
        if newly_clipped_share(values, statistics) > NEWLY_CLIPPED_SHARE {
            failures.push(SelfCheckFailure::Clipping);
        }
        if !tint_improved(values, statistics) {
            failures.push(SelfCheckFailure::Tint);
        }
        if !skin_improved(values, statistics) {
            failures.push(SelfCheckFailure::Skin);
        }
        if noise_increase(values, statistics) > NOISE_INCREASE {
            failures.push(SelfCheckFailure::Noise);
        }
        if predicted_colourfulness(values, statistics) > HEALTHY_COLOURFULNESS {
            failures.push(SelfCheckFailure::Colourfulness);
        }
        failures
    }
}

fn safe_lift() -> ColourValues {
    ColourValues {
        contrast: 1.03,
        colour: 1.04,
        ..ColourValues::default()
    }
}

fn newly_clipped_share(values: &ColourValues, statistics: &ShotStatistics) -> f64 {
    let shown = statistics.brightness.displayed();
    let before = clipped_share(shown, &ColourValues::default());
    let after = clipped_share(shown, values);
    (after - before).max(0.0)
}

fn clipped_share(brightness: BrightnessPercentiles, values: &ColourValues) -> f64 {
    let levels = brightness.all();
    let offsets: Vec<(f64, f32)> = CLIP_FRACTIONS
        .iter()
        .zip(levels)
        .map(|(fraction, level)| {
            (
                *fraction,
                ToneMath::offset_luma(level, values.black, values.white),
            )
        })
        .collect();
    let toned: Vec<(f64, f32)> = CLIP_FRACTIONS
        .iter()
        .zip(levels)
        .map(|(fraction, level)| {
            let value = ToneMath::tone(
                level,
                values.black,
                values.white,
                values.gamma,
                values.contrast,
            );
            (*fraction, value)
        })
        .collect();
    clipped_low(&offsets) + clipped_high(&toned)
}

fn clipped_low(points: &[(f64, f32)]) -> f64 {
    if !points.first().is_some_and(|&(_, first)| first < 0.0) {
        return 0.0;
    }
    for pair in points.windows(2) {
        if let [(low_fraction, low), (high_fraction, high)] = pair
            && *low < 0.0
            && *high >= 0.0
        {
            let span = high - low;
            let t = if span > 0.0 { -low / span } else { 0.0 };
            return low_fraction + f64::from(t) * (high_fraction - low_fraction);
        }
    }
    points.last().map_or(0.0, |(fraction, _)| *fraction)
}

fn clipped_high(points: &[(f64, f32)]) -> f64 {
    let Some(&(_, last)) = points.last() else {
        return 0.0;
    };
    if last <= 1.0 {
        return 0.0;
    }
    let Some(&(first_fraction, first)) = points.first() else {
        return 0.0;
    };
    if first > 1.0 {
        return 1.0 - first_fraction;
    }
    for pair in points.windows(2) {
        if let [(low_fraction, low), (high_fraction, high)] = pair
            && *low <= 1.0
            && *high > 1.0
        {
            let span = high - low;
            let t = if span > 0.0 { (1.0 - low) / span } else { 0.0 };
            let crossing = low_fraction + f64::from(t) * (high_fraction - low_fraction);
            return 1.0 - crossing;
        }
    }
    0.0
}

fn tint_improved(values: &ColourValues, statistics: &ShotStatistics) -> bool {
    let original = statistics.mid_tint;
    if original.magnitude() <= MINIMUM_ESTIMATE {
        return true;
    }
    if values.mid_tint.magnitude() <= 1e-6 {
        return true;
    }
    let remaining = original - values.mid_tint;
    if remaining.magnitude() >= original.magnitude() {
        return false;
    }
    remaining.dot(original) >= 0.0
}

fn skin_improved(values: &ColourValues, statistics: &ShotStatistics) -> bool {
    let Some(skin) = statistics.skin_tint.filter(|_| statistics.face_count > 0) else {
        return true;
    };
    let before = skin_distance(skin);
    let after = skin_distance(skin - values.mid_tint);
    after <= before + 0.0001
}

fn skin_distance(tint: Vec2) -> f64 {
    if tint.magnitude() <= 1e-5 {
        return 0.0;
    }
    let hue = f64::from(tint.y).atan2(f64::from(tint.x)) * 180.0 / PI;
    let delta = (hue - SKIN_CENTRE_DEGREES).abs();
    let wrapped = delta.min(360.0 - delta);
    (wrapped - SKIN_HALF_WIDTH_DEGREES).max(0.0)
}

fn noise_increase(values: &ColourValues, statistics: &ShotStatistics) -> f64 {
    let contrast = f64::from(values.contrast.max(0.01));
    let colour = f64::from(values.colour.max(0.01));
    contrast * (1.0 + (colour - 1.0) * noise_per_colour(statistics))
}

fn noise_per_colour(statistics: &ShotStatistics) -> f64 {
    0.8 * f64::from((statistics.noise * 40.0).clamp(0.2, 1.0))
}

pub(super) fn colour_headroom(statistics: &ShotStatistics, contrast: f32) -> f32 {
    let room = (NOISE_INCREASE - NOISE_MARGIN) / f64::from(contrast) - 1.0;
    (room / noise_per_colour(statistics)).max(0.0) as f32
}

fn predicted_colourfulness(values: &ColourValues, statistics: &ShotStatistics) -> f64 {
    f64::from(statistics.colourfulness)
        * f64::from(values.colour)
        * (1.0 + f64::from(values.contrast - 1.0) * 0.5)
}

fn halved(values: ColourValues, failures: &[SelfCheckFailure]) -> ColourValues {
    let has = |failure: SelfCheckFailure| failures.contains(&failure);
    let mut result = values;
    if has(SelfCheckFailure::Clipping) {
        result.black *= 0.5;
        result.white *= 0.5;
        result.contrast = 1.0 + (result.contrast - 1.0) * 0.5;
    }
    if has(SelfCheckFailure::Tint) || has(SelfCheckFailure::Skin) {
        result.shadow_tint = result.shadow_tint * 0.5;
        result.mid_tint = result.mid_tint * 0.5;
        result.highlight_tint = result.highlight_tint * 0.5;
    }
    if has(SelfCheckFailure::Skin)
        || has(SelfCheckFailure::Noise)
        || has(SelfCheckFailure::Colourfulness)
    {
        result.colour = 1.0 + (result.colour - 1.0) * 0.5;
    }
    if has(SelfCheckFailure::Noise) {
        result.contrast = 1.0 + (result.contrast - 1.0) * 0.5;
    }
    result
}
