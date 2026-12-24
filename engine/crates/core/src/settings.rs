// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::{SizeSetting, TrimRange};
use temperline_colour::ManualAdjustment;
use temperline_gpu::DetailLevel;
use temperline_model::{ClipInfo, DisplayShape, ScanSource, ScanType, VideoCodec};

const HEVC_QUALITY: f32 = 0.65;
const H264_QUALITY: f32 = 0.7;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldOrderSetting {
    #[default]
    Automatic,
    TopFirst,
    BottomFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShapeSetting {
    #[default]
    Automatic,
    FourByThree,
    SixteenByNine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipSettings {
    pub field_order: FieldOrderSetting,
    pub shape: ShapeSetting,
    pub auto_colour: bool,
    pub amount: f64,
    pub brightness: f64,
    pub contrast: f64,
    pub warmth: f64,
    pub colour: f64,
    pub trim: Option<TrimRange>,
    pub stabilisation: Option<f64>,
    pub remaster: bool,
}

impl Default for ClipSettings {
    fn default() -> Self {
        Self {
            field_order: FieldOrderSetting::Automatic,
            shape: ShapeSetting::Automatic,
            auto_colour: true,
            amount: PERCENT,
            brightness: 0.0,
            contrast: 0.0,
            warmth: 0.0,
            colour: 0.0,
            trim: None,
            stabilisation: None,
            remaster: true,
        }
    }
}

impl ClipSettings {
    pub fn manual_adjustment(&self) -> ManualAdjustment {
        let share = |value: f64| (value / PERCENT) as f32;
        ManualAdjustment {
            auto_colour: self.auto_colour,
            amount: share(self.amount),
            brightness: share(self.brightness),
            contrast: share(self.contrast),
            warmth: share(self.warmth),
            colour: share(self.colour),
        }
    }

    pub fn applied(&self, info: &ClipInfo) -> ClipInfo {
        let mut result = info.clone();
        let chosen = match self.field_order {
            FieldOrderSetting::Automatic => None,
            FieldOrderSetting::TopFirst => Some(ScanType::TopFirst),
            FieldOrderSetting::BottomFirst => Some(ScanType::BottomFirst),
        };
        if let Some(scan) = chosen {
            (result.scan, result.scan_source) = (scan, ScanSource::User);
        }
        match self.shape {
            ShapeSetting::Automatic => {}
            ShapeSetting::FourByThree => result.shape = DisplayShape::FourByThree,
            ShapeSetting::SixteenByNine => result.shape = DisplayShape::SixteenByNine,
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSettings {
    pub codec: VideoCodec,
    pub size: SizeSetting,
    pub detail: DetailLevel,
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            codec: VideoCodec::Hevc,
            size: SizeSetting::Hd720,
            detail: DetailLevel::Natural,
        }
    }
}

impl OutputSettings {
    pub(crate) fn quality(&self) -> f32 {
        match self.codec {
            VideoCodec::Hevc => HEVC_QUALITY,
            VideoCodec::H264 => H264_QUALITY,
        }
    }
}
