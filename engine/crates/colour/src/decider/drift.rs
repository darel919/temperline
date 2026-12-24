// SPDX-License-Identifier: AGPL-3.0-only

use super::ColourDecider;
use super::limits::{Protection, TINT_LIMIT};
use crate::statistics::ShotStatistics;
use crate::values::ColourValues;
use crate::vec2::Vec2;

const DRIFT_ANGLE_DEGREES: f64 = 10.0;
const DRIFT_MAGNITUDE: f32 = 0.02;
const DRIFT_PULL: f32 = 0.8;
pub(super) const SECTION_COUNT: usize = 4;

type ToneField = fn(&ColourValues) -> f32;

const TONE_TOLERANCES: [(ToneField, f32); 5] = [
    (|values| values.black, 1.5),
    (|values| values.white, 2.0),
    (|values| values.gamma, 0.02),
    (|values| values.contrast, 0.015),
    (|values| values.colour, 0.03),
];

impl ColourDecider {
    pub(super) fn drift_steps(
        base: ColourValues,
        statistics: &ShotStatistics,
        confidence: f32,
    ) -> Vec<ColourValues> {
        let tones = Self::tone_drift(base, statistics);
        let tints = Self::tint_drift(statistics, confidence);
        if tones.is_none() && tints.is_none() {
            return vec![base];
        }
        (0..SECTION_COUNT)
            .map(|index| {
                let mut step = tones
                    .as_ref()
                    .and_then(|steps| steps.get(index).copied())
                    .unwrap_or(base);
                if let Some(delta) = tints.as_ref().and_then(|deltas| deltas.get(index)) {
                    step.shadow_tint = (step.shadow_tint + *delta).clamp_magnitude(TINT_LIMIT);
                    step.mid_tint = (step.mid_tint + *delta).clamp_magnitude(TINT_LIMIT);
                    step.highlight_tint =
                        (step.highlight_tint + *delta).clamp_magnitude(TINT_LIMIT);
                }
                step
            })
            .collect()
    }

    fn tint_drift(statistics: &ShotStatistics, confidence: f32) -> Option<Vec<Vec2>> {
        let quarters = &statistics.quarter_tints;
        let protection = Protection::from_statistics(statistics);
        if quarters.len() != SECTION_COUNT
            || confidence <= 0.0
            || !protection.allows_cast_correction()
        {
            return None;
        }
        let mean = Vec2::average(quarters);
        let magnitude_spread = quarters
            .iter()
            .map(|quarter| (*quarter - mean).magnitude())
            .fold(0.0_f32, f32::max);
        let angle_spread = Self::maximum_angle(quarters);
        if angle_spread <= DRIFT_ANGLE_DEGREES && magnitude_spread <= DRIFT_MAGNITUDE {
            return None;
        }
        Some(
            quarters
                .iter()
                .map(|quarter| protection.drift((*quarter - mean) * DRIFT_PULL * confidence))
                .collect(),
        )
    }

    fn tone_drift(base: ColourValues, statistics: &ShotStatistics) -> Option<Vec<ColourValues>> {
        if statistics.sections.len() != SECTION_COUNT {
            return None;
        }
        let steps: Vec<ColourValues> = statistics
            .sections
            .iter()
            .map(|section| {
                let mut local = statistics.clone();
                local.brightness = section.brightness;
                local.clipped_share = section.clipped_share;
                local.noise = section.noise;
                local.colourfulness = section.colourfulness;
                local.mean_luma = section.mean_luma;
                let (steady, _) = Self::steady(&local);
                let target = base.blended(&steady, DRIFT_PULL);
                ColourValues {
                    black: target.black,
                    white: target.white,
                    gamma: target.gamma,
                    contrast: target.contrast,
                    colour: target.colour,
                    ..base
                }
            })
            .collect();
        let drifts = TONE_TOLERANCES.iter().any(|(field, tolerance)| {
            let (low, high) = steps
                .iter()
                .map(field)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), value| {
                    (low.min(value), high.max(value))
                });
            high - low > *tolerance
        });
        drifts.then_some(steps)
    }
}
