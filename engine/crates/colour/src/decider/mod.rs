// SPDX-License-Identifier: AGPL-3.0-only

mod drift;
mod limits;
mod self_check;

use std::f32::consts::FRAC_1_SQRT_2;

use crate::correction::ShotCorrection;
use crate::reason::ShotReason;
use crate::statistics::{BrightnessPercentiles, ShotStatistics};
use crate::values::ColourValues;
use crate::vec2::Vec2;

pub use self_check::SelfCheckFailure;

pub(crate) const GREEN_AXIS: Vec2 = Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
pub(crate) const ORANGE_AXIS: Vec2 = Vec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);

const FULL_AGREEMENT_DEGREES: f64 = 3.0;
const NO_AGREEMENT_DEGREES: f64 = 8.0;
const MINIMUM_ESTIMATE: f32 = 0.002;
const CAMERA_WARMTH: f32 = 0.02;
const ALREADY_WARM: f32 = 0.015;

pub struct ColourDecider;

impl ColourDecider {
    pub fn corrections(shots: &[ShotStatistics]) -> Vec<ShotCorrection> {
        shots.iter().map(Self::correction).collect()
    }

    pub fn correction(statistics: &ShotStatistics) -> ShotCorrection {
        let (values, confidence) = Self::steady(statistics);
        let steps = Self::drift_steps(values, statistics, confidence);
        let reason = Self::reasons(&values, statistics, steps.len());
        ShotCorrection::new(steps, confidence, reason)
    }

    pub fn agreement_confidence(estimates: &[Vec2]) -> f64 {
        if estimates.len() < 2 {
            return 1.0;
        }
        let maximum = Self::maximum_angle(estimates);
        if maximum <= FULL_AGREEMENT_DEGREES {
            1.0
        } else if maximum >= NO_AGREEMENT_DEGREES {
            0.0
        } else {
            (NO_AGREEMENT_DEGREES - maximum) / (NO_AGREEMENT_DEGREES - FULL_AGREEMENT_DEGREES)
        }
    }

    fn steady(statistics: &ShotStatistics) -> (ColourValues, f32) {
        let estimates = Self::tint_estimates(statistics);
        let confidence = Self::agreement_confidence(&estimates);
        let reference = Vec2::average(&estimates);
        let mut values = Self::base_values(statistics, confidence, reference);
        limits::apply_protection(&mut values, statistics);
        values = limits::clamped(values);
        let checked = Self::self_checked(values, statistics);
        (warmed(checked, statistics), confidence as f32)
    }

    fn tint_estimates(statistics: &ShotStatistics) -> Vec<Vec2> {
        let shadow = statistics.shadow_tint;
        let mid = statistics.mid_tint;
        let highlight = statistics.highlight_tint;
        let mut estimates = vec![
            shadow * 0.5 + mid * 0.5,
            shadow * 0.2 + mid * 0.35 + highlight * 0.45,
            highlight,
        ];
        if let Some(skin) = statistics.skin_tint.filter(|_| statistics.face_count > 0) {
            estimates.push(skin);
        }
        estimates.retain(|estimate| estimate.magnitude() >= MINIMUM_ESTIMATE);
        estimates
    }

    fn maximum_angle(values: &[Vec2]) -> f64 {
        let mut maximum = 0.0_f64;
        for (index, first) in values.iter().enumerate() {
            for second in values.iter().skip(index + 1) {
                maximum = maximum.max(Self::angle(*first, *second));
            }
        }
        maximum
    }

    fn angle(first: Vec2, second: Vec2) -> f64 {
        let denominator = f64::from(first.magnitude() * second.magnitude());
        if denominator <= 0.0 {
            return 0.0;
        }
        let cosine = f64::from(first.dot(second)) / denominator;
        cosine.clamp(-1.0, 1.0).acos() * 180.0 / std::f64::consts::PI
    }

    fn base_values(statistics: &ShotStatistics, confidence: f64, reference: Vec2) -> ColourValues {
        let scale = confidence as f32;
        let shown = statistics.brightness.displayed();
        let contrast = contrast_lift(statistics);
        ColourValues {
            black: black_fix(shown),
            white: white_fix(shown),
            gamma: gamma_fix(shown),
            contrast,
            colour: colour_lift(statistics, contrast),
            shadow_tint: cast_correction(statistics.shadow_tint, reference, scale),
            mid_tint: cast_correction(statistics.mid_tint, reference, scale),
            highlight_tint: cast_correction(statistics.highlight_tint, reference, scale),
        }
    }

    fn reasons(
        values: &ColourValues,
        statistics: &ShotStatistics,
        step_count: usize,
    ) -> ShotReason {
        let mut reason = ShotReason::default();
        let tint = values.mid_tint;
        let green = tint.dot(GREEN_AXIS);
        let orange = tint.dot(ORANGE_AXIS);
        let flags = [
            (green > MINIMUM_ESTIMATE, ShotReason::REMOVED_GREEN_TINT),
            (green < -MINIMUM_ESTIMATE, ShotReason::REMOVED_MAGENTA_TINT),
            (orange > MINIMUM_ESTIMATE, ShotReason::REMOVED_WARM_CAST),
            (orange < -MINIMUM_ESTIMATE, ShotReason::REMOVED_COOL_CAST),
            (
                tint.magnitude() <= MINIMUM_ESTIMATE,
                ShotReason::NO_CAST_FOUND,
            ),
            (values.black < -0.5, ShotReason::DEEPENED_BLACKS),
            (values.white > 0.5, ShotReason::BRIGHTENED_WHITES),
            (values.gamma < 0.99, ShotReason::OPENED_SHADOWS),
            (values.contrast > 1.01, ShotReason::LIFTED_CONTRAST),
            (values.colour > 1.01, ShotReason::LIFTED_COLOUR),
            (statistics.noise > 0.05, ShotReason::HELD_BACK_NOISE),
            (statistics.face_count > 0, ShotReason::PROTECTED_FACES),
            (
                limits::Protection::from_statistics(statistics) != limits::Protection::None,
                ShotReason::PROTECTED_SCENE,
            ),
            (step_count > 1, ShotReason::DRIFT_BLENDED),
        ];
        for (set, flag) in flags {
            if set {
                reason.insert(flag);
            }
        }
        reason
    }
}

fn cast_correction(tint: Vec2, reference: Vec2, confidence: f32) -> Vec2 {
    if confidence <= 0.0 {
        return Vec2::ZERO;
    }
    if reference.magnitude() >= MINIMUM_ESTIMATE
        && ColourDecider::angle(tint, reference) > NO_AGREEMENT_DEGREES
    {
        return Vec2::ZERO;
    }
    let green = tint.dot(GREEN_AXIS) * 0.8;
    let orange = tint.dot(ORANGE_AXIS) * 0.5;
    (GREEN_AXIS * green + ORANGE_AXIS * orange) * confidence
}

fn warmed(values: ColourValues, statistics: &ShotStatistics) -> ColourValues {
    let protection = limits::Protection::from_statistics(statistics);
    if !protection.allows_camera_warmth() {
        return values;
    }
    let warmth_left = (1.0 - statistics.mid_tint.dot(ORANGE_AXIS) / ALREADY_WARM).clamp(0.0, 1.0);
    let shift = Vec2::new(1.0, -1.0) * (CAMERA_WARMTH * warmth_left);
    limits::clamped(ColourValues {
        shadow_tint: values.shadow_tint + shift * 0.5,
        mid_tint: values.mid_tint + shift,
        highlight_tint: values.highlight_tint + shift * 0.5,
        ..values
    })
}

fn black_fix(brightness: BrightnessPercentiles) -> f32 {
    if brightness.p0_5 <= 0.02 {
        return 0.0;
    }
    let shadow_detail_room = ((brightness.p50 - brightness.p0_5 - 0.05) / 0.15).clamp(0.0, 1.0);
    -((brightness.p0_5 - 0.012) * 255.0 * 0.7).min(14.0) * shadow_detail_room
}

fn white_fix(brightness: BrightnessPercentiles) -> f32 {
    if brightness.p99_5 >= 0.95 {
        return 0.0;
    }
    ((0.97 - brightness.p99_5) * 255.0 * 0.8).min(22.0)
}

fn gamma_fix(brightness: BrightnessPercentiles) -> f32 {
    if brightness.p50 >= 0.38 {
        return 1.0;
    }
    let signal = (brightness.p50 / 0.1).min(1.0);
    (1.0 - (0.38 - brightness.p50) * 0.6 * signal).max(0.85)
}

fn contrast_lift(statistics: &ShotStatistics) -> f32 {
    let mut lift: f32 = 1.06;
    if statistics.brightness.displayed().spread() > 0.86 {
        lift = 1.02;
    }
    if statistics.clipped_share > 0.02 {
        lift = lift.min(1.03);
    }
    lift
}

fn colour_lift(statistics: &ShotStatistics, contrast: f32) -> f32 {
    let muted = (0.25 - statistics.colourfulness).max(0.0);
    let mut boost = (0.08 + 1.6 * muted).min(0.5);
    let darkness = (statistics.mean_luma * 3.0).clamp(0.6, 1.0);
    let noise_hold = 1.0 - (statistics.noise * 10.0).clamp(0.0, 0.75);
    boost *= darkness * noise_hold;
    1.0 + boost
        .min(self_check::colour_headroom(statistics, contrast))
        .max(0.02)
}
