// SPDX-License-Identifier: AGPL-3.0-only

mod margins;
mod tally;

use margins::Margins;
use tally::{FrameTally, TintTally};

use crate::scene::SceneHints;
use crate::statistics::{BrightnessPercentiles, ShotStatistics, ToneStatistics};
use temperline_model::VideoFrame;

pub const FRAME_LIMIT: usize = 32;
const SECTION_COUNT: usize = 4;
const HISTOGRAM_LEVELS: f64 = 255.0;

pub struct ShotMeasurer;

impl ShotMeasurer {
    pub fn measure(frames: &[VideoFrame], scene: &SceneHints) -> ShotStatistics {
        let Some(first) = frames.first() else {
            return empty_statistics(scene);
        };
        let margins = Margins::detect(&first.luma);
        let sampled = sampled_frames(frames);
        let mut total = FrameTally::default();
        let mut quarters = vec![FrameTally::default(); SECTION_COUNT];
        for (index, frame) in sampled.iter().enumerate() {
            let tally = FrameTally::tally(frame, &margins);
            let quarter = (index * SECTION_COUNT / sampled.len().max(1)).min(SECTION_COUNT - 1);
            if let Some(slot) = quarters.get_mut(quarter) {
                slot.merge(&tally);
            }
            total.merge(&tally);
        }
        let sections = if sampled.len() >= SECTION_COUNT {
            quarters.iter().map(tone).collect()
        } else {
            Vec::new()
        };
        let mids: Vec<TintTally> = quarters.iter().map(|quarter| quarter.mid).collect();
        let mut result = statistics(&total, &mids, frames, scene);
        result.sections = sections;
        result
    }
}

fn tone(tally: &FrameTally) -> ToneStatistics {
    ToneStatistics {
        brightness: percentiles(&tally.luma_histogram),
        clipped_share: if tally.sampled > 0 {
            tally.clipped as f32 / tally.sampled as f32
        } else {
            0.0
        },
        noise: noise_level(&tally.gradient_histogram),
        colourfulness: if tally.chroma_count > 0 {
            (tally.chroma_magnitude / tally.chroma_count as f64 / 128.0) as f32
        } else {
            0.0
        },
        mean_luma: if tally.sampled > 0 {
            (tally.luma_sum / tally.sampled as f64 / HISTOGRAM_LEVELS) as f32
        } else {
            0.0
        },
    }
}

fn statistics(
    total: &FrameTally,
    quarters: &[TintTally],
    frames: &[VideoFrame],
    scene: &SceneHints,
) -> ShotStatistics {
    let measured = tone(total);
    let mid_tint = total.mid.average();
    ShotStatistics {
        brightness: measured.brightness,
        clipped_share: measured.clipped_share,
        noise: measured.noise,
        colourfulness: measured.colourfulness,
        mean_luma: measured.mean_luma,
        shadow_tint: total.shadow.average(),
        mid_tint,
        highlight_tint: total.highlight.average(),
        quarter_tints: quarters
            .iter()
            .map(|quarter| {
                if quarter.count() > 0 {
                    quarter.average()
                } else {
                    mid_tint
                }
            })
            .collect(),
        skin_tint: scene.skin_tint,
        face_count: scene.face_count,
        has_people: scene.has_people,
        scene_labels: scene.labels.clone(),
        scene_kind: scene.scene_kind,
        is_monochrome: scene.is_monochrome || measured.colourfulness < 0.02,
        is_night_shot: scene.is_night_shot,
        frame_count: frames.len(),
        duration: duration(frames),
        ..ShotStatistics::default()
    }
}

fn empty_statistics(scene: &SceneHints) -> ShotStatistics {
    ShotStatistics {
        brightness: BrightnessPercentiles {
            p0_5: 0.0,
            p5: 0.0,
            p50: 0.0,
            p95: 0.0,
            p99_5: 0.0,
        },
        clipped_share: 0.0,
        noise: 0.0,
        colourfulness: 0.0,
        mean_luma: 0.0,
        quarter_tints: Vec::new(),
        skin_tint: scene.skin_tint,
        face_count: scene.face_count,
        has_people: scene.has_people,
        scene_labels: scene.labels.clone(),
        scene_kind: scene.scene_kind,
        is_monochrome: scene.is_monochrome,
        is_night_shot: scene.is_night_shot,
        frame_count: 0,
        duration: 0.0,
        ..ShotStatistics::default()
    }
}

fn sampled_frames(frames: &[VideoFrame]) -> Vec<&VideoFrame> {
    if frames.len() <= FRAME_LIMIT {
        return frames.iter().collect();
    }
    let last = (frames.len() - 1) as f64;
    let span = (FRAME_LIMIT - 1) as f64;
    (0..FRAME_LIMIT)
        .filter_map(|index| {
            let position = index as f64 * last / span;
            frames.get(position.round() as usize)
        })
        .collect()
}

fn percentiles(histogram: &[usize]) -> BrightnessPercentiles {
    BrightnessPercentiles {
        p0_5: percentile(0.005, histogram),
        p5: percentile(0.05, histogram),
        p50: percentile(0.5, histogram),
        p95: percentile(0.95, histogram),
        p99_5: percentile(0.995, histogram),
    }
}

fn percentile(fraction: f64, histogram: &[usize]) -> f32 {
    let total: usize = histogram.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let target = fraction * total as f64;
    let mut cumulative = 0usize;
    for (value, count) in histogram.iter().enumerate() {
        cumulative += count;
        if cumulative as f64 >= target {
            return value as f32 / 255.0;
        }
    }
    1.0
}

fn noise_level(histogram: &[usize]) -> f32 {
    let total: usize = histogram.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let half = total as f64 / 2.0;
    let mut cumulative = 0usize;
    let mut median = 0usize;
    for (value, count) in histogram.iter().enumerate() {
        cumulative += count;
        if cumulative as f64 >= half {
            median = value;
            break;
        }
    }
    let limit = median.max(1);
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for (value, &occurrences) in histogram.iter().enumerate().take(limit + 1) {
        sum += (value * occurrences) as f64;
        count += occurrences;
    }
    if count == 0 {
        return 0.0;
    }
    (sum / count as f64 / 255.0) as f32
}

fn duration(frames: &[VideoFrame]) -> f64 {
    match (frames.first(), frames.last()) {
        (Some(first), Some(last)) if frames.len() > 1 => {
            (last.presentation_time - first.presentation_time).seconds()
        }
        _ => 0.0,
    }
}
