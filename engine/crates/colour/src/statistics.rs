// SPDX-License-Identifier: AGPL-3.0-only

use crate::scene::SceneKind;
use crate::vec2::Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrightnessPercentiles {
    pub p0_5: f32,
    pub p5: f32,
    pub p50: f32,
    pub p95: f32,
    pub p99_5: f32,
}

impl BrightnessPercentiles {
    pub const NORMAL: Self = Self {
        p0_5: 0.03,
        p5: 0.08,
        p50: 0.45,
        p95: 0.9,
        p99_5: 0.97,
    };

    pub fn displayed(self) -> Self {
        let shown = |value: f32| ((value * 255.0 - 16.0) / 219.0).clamp(0.0, 1.0);
        Self {
            p0_5: shown(self.p0_5),
            p5: shown(self.p5),
            p50: shown(self.p50),
            p95: shown(self.p95),
            p99_5: shown(self.p99_5),
        }
    }

    pub fn spread(self) -> f32 {
        self.p95 - self.p5
    }

    pub fn all(self) -> [f32; 5] {
        [self.p0_5, self.p5, self.p50, self.p95, self.p99_5]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToneStatistics {
    pub brightness: BrightnessPercentiles,
    pub clipped_share: f32,
    pub noise: f32,
    pub colourfulness: f32,
    pub mean_luma: f32,
}

impl Default for ToneStatistics {
    fn default() -> Self {
        Self {
            brightness: BrightnessPercentiles::NORMAL,
            clipped_share: 0.0,
            noise: 0.02,
            colourfulness: 0.1,
            mean_luma: 0.45,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShotStatistics {
    pub brightness: BrightnessPercentiles,
    pub clipped_share: f32,
    pub noise: f32,
    pub colourfulness: f32,
    pub mean_luma: f32,
    pub shadow_tint: Vec2,
    pub mid_tint: Vec2,
    pub highlight_tint: Vec2,
    pub quarter_tints: Vec<Vec2>,
    pub sections: Vec<ToneStatistics>,
    pub skin_tint: Option<Vec2>,
    pub face_count: usize,
    pub has_people: bool,
    pub scene_labels: Vec<String>,
    pub scene_kind: SceneKind,
    pub is_monochrome: bool,
    pub is_night_shot: bool,
    pub frame_count: usize,
    pub duration: f64,
    pub recorded_at_unix_seconds: Option<f64>,
}

impl Default for ShotStatistics {
    fn default() -> Self {
        Self {
            brightness: BrightnessPercentiles::NORMAL,
            clipped_share: 0.0,
            noise: 0.02,
            colourfulness: 0.1,
            mean_luma: 0.45,
            shadow_tint: Vec2::ZERO,
            mid_tint: Vec2::ZERO,
            highlight_tint: Vec2::ZERO,
            quarter_tints: Vec::new(),
            sections: Vec::new(),
            skin_tint: None,
            face_count: 0,
            has_people: false,
            scene_labels: Vec::new(),
            scene_kind: SceneKind::Daylight,
            is_monochrome: false,
            is_night_shot: false,
            frame_count: 0,
            duration: 0.0,
            recorded_at_unix_seconds: None,
        }
    }
}
