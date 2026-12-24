// SPDX-License-Identifier: AGPL-3.0-only

use super::camera_path::CameraPath;
use super::frame_correction::FrameCorrection;
use super::path_smoother::PathSmoother;
use super::support_gate;

const FULL_STRENGTH: f32 = 0.3;
const SHIFT_SHARE: f32 = 0.8;
const ANGLE_SHARE: f32 = 0.4;

#[derive(Debug, Clone, PartialEq)]
pub struct StabilisationPlan {
    times: Vec<f64>,
    corrections: Vec<FrameCorrection>,
}

impl StabilisationPlan {
    pub const DEFAULT_STRENGTH: f64 = 15.0;

    pub fn off() -> Self {
        Self {
            times: Vec::new(),
            corrections: Vec::new(),
        }
    }

    pub fn new(path: &CameraPath, strength: f64, display_aspect: f32) -> Self {
        let amount = ((strength / 100.0).clamp(0.0, 1.0) as f32) * FULL_STRENGTH;
        let times = path.times();
        let (Some(&first), Some(&last)) = (times.first(), times.last()) else {
            return Self::off();
        };
        if amount.is_nan() || amount <= 0.0 || times.len() < 2 || last <= first {
            return Self::off();
        }
        let zoom = 1.0 + 0.01 + 0.09 * amount;
        let margin = (zoom - 1.0) / (2.0 * zoom);
        let rate = (times.len() - 1) as f64 / (last - first);
        let radius = ((0.06 + 0.4 * f64::from(amount)) * rate).max(1.0);
        let smoother = PathSmoother::new(times.len(), radius);
        let weights = support_gate::weights(path.support(), rate);
        let x = offsets(&smoother, path.x(), margin * SHIFT_SHARE, &weights);
        let y = offsets(&smoother, path.y(), margin * SHIFT_SHARE, &weights);
        let angle = offsets(
            &smoother,
            path.angle(),
            margin * ANGLE_SHARE / display_aspect,
            &weights,
        );
        let corrections = x
            .into_iter()
            .zip(y)
            .zip(angle)
            .map(|((x, y), angle)| FrameCorrection { x, y, angle, zoom })
            .collect();
        Self {
            times: times.to_vec(),
            corrections,
        }
    }

    pub fn correction(&self, time: f64) -> Option<FrameCorrection> {
        if self.times.is_empty() {
            return None;
        }
        let mut low = 0;
        let mut high = self.times.len() - 1;
        while low < high {
            let middle = (low + high) / 2;
            if self.times[middle] < time {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if low > 0 && time - self.times[low - 1] < self.times[low] - time {
            low -= 1;
        }
        self.corrections.get(low).copied()
    }
}

fn offsets(smoother: &PathSmoother, values: &[f32], limit: f32, weights: &[f32]) -> Vec<f32> {
    smoother
        .smooth(values, limit)
        .into_iter()
        .zip(values)
        .zip(weights)
        .map(|((smoothed, value), weight)| (smoothed - value) * weight)
        .collect()
}
