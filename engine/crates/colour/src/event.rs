// SPDX-License-Identifier: AGPL-3.0-only

use crate::correction::ShotCorrection;
use crate::reason::ShotReason;
use crate::scene::SceneKind;
use crate::values::ColourValues;

pub const WINDOW_SECONDS: f64 = 600.0;
pub const PULL: f32 = 0.3;

#[derive(Debug, Clone, PartialEq)]
pub struct EventClip {
    pub correction: ShotCorrection,
    pub recorded_at_unix_seconds: f64,
    pub scene_kind: SceneKind,
}

pub struct SameEventMatching;

impl SameEventMatching {
    pub fn harmonize(clips: &[EventClip]) -> Vec<EventClip> {
        clips
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let neighbours: Vec<ShotCorrection> = clips
                    .iter()
                    .enumerate()
                    .filter(|(other_index, other)| {
                        *other_index != index
                            && other.scene_kind == entry.scene_kind
                            && (other.recorded_at_unix_seconds - entry.recorded_at_unix_seconds)
                                .abs()
                                <= WINDOW_SECONDS
                    })
                    .map(|(_, other)| other.correction.clone())
                    .collect();
                EventClip {
                    correction: pulled(&entry.correction, &neighbours),
                    recorded_at_unix_seconds: entry.recorded_at_unix_seconds,
                    scene_kind: entry.scene_kind,
                }
            })
            .collect()
    }
}

fn pulled(correction: &ShotCorrection, others: &[ShotCorrection]) -> ShotCorrection {
    if others.is_empty() {
        return correction.clone();
    }
    let steps: Vec<ColourValues> = correction
        .steps()
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let matching: Vec<ColourValues> =
                others.iter().map(|other| other.step_at(index)).collect();
            step.blended(&average_values(&matching), PULL)
        })
        .collect();
    let mut reason = correction.reason;
    reason.insert(ShotReason::SAME_EVENT_MATCHED);
    ShotCorrection::new(steps, correction.confidence, reason)
}

fn average_values(values: &[ColourValues]) -> ColourValues {
    if values.is_empty() {
        return ColourValues::default();
    }
    let mut total = ColourValues {
        gamma: 0.0,
        contrast: 0.0,
        colour: 0.0,
        ..ColourValues::default()
    };
    for value in values {
        total.black += value.black;
        total.white += value.white;
        total.gamma += value.gamma;
        total.contrast += value.contrast;
        total.colour += value.colour;
        total.shadow_tint = total.shadow_tint + value.shadow_tint;
        total.mid_tint = total.mid_tint + value.mid_tint;
        total.highlight_tint = total.highlight_tint + value.highlight_tint;
    }
    let count = values.len() as f32;
    total.black /= count;
    total.white /= count;
    total.gamma /= count;
    total.contrast /= count;
    total.colour /= count;
    total.shadow_tint = total.shadow_tint / count;
    total.mid_tint = total.mid_tint / count;
    total.highlight_tint = total.highlight_tint / count;
    total
}
