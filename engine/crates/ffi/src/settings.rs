// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::{SizeSetting, TrimRange};
use temperline_core::{ClipSettings, FieldOrderSetting, OutputSettings, ShapeSetting};
use temperline_model::VideoCodec;

use crate::engine::detail_level;
use crate::status::Failure;

pub const TL_FIELD_ORDER_AUTOMATIC: u32 = 0;
pub const TL_FIELD_ORDER_TOP_FIRST: u32 = 1;
pub const TL_FIELD_ORDER_BOTTOM_FIRST: u32 = 2;
pub const TL_SHAPE_AUTOMATIC: u32 = 0;
pub const TL_CODEC_HEVC: u32 = 0;
pub const TL_CODEC_H264: u32 = 1;
pub const TL_SIZE_ORIGINAL: u32 = 0;
pub const TL_SIZE_HD720: u32 = 1;
pub const TL_SIZE_HD1080: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TlClipSettings {
    pub field_order: u32,
    pub shape: u32,
    pub amount: f64,
    pub brightness: f64,
    pub contrast: f64,
    pub warmth: f64,
    pub colour: f64,
    pub trim_start: f64,
    pub trim_end: f64,
    pub stabilisation: f64,
    pub has_trim_start: bool,
    pub has_trim_end: bool,
    pub has_stabilisation: bool,
    pub auto_colour: bool,
    pub remaster: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TlOutputSettings {
    pub codec: u32,
    pub size: u32,
    pub detail: u32,
}

fn finite(value: f64) -> Result<f64, Failure> {
    Some(value)
        .filter(|value| value.is_finite())
        .ok_or_else(Failure::invalid_argument)
}

fn optional(present: bool, value: f64) -> Result<Option<f64>, Failure> {
    present.then(|| finite(value)).transpose()
}

pub(crate) fn clip_settings(wanted: &TlClipSettings) -> Result<ClipSettings, Failure> {
    let field_order = match wanted.field_order {
        TL_FIELD_ORDER_AUTOMATIC => FieldOrderSetting::Automatic,
        TL_FIELD_ORDER_TOP_FIRST => FieldOrderSetting::TopFirst,
        TL_FIELD_ORDER_BOTTOM_FIRST => FieldOrderSetting::BottomFirst,
        _ => return Err(Failure::invalid_argument()),
    };
    let shape = match wanted.shape {
        TL_SHAPE_AUTOMATIC => ShapeSetting::Automatic,
        crate::TL_SHAPE_FOUR_BY_THREE => ShapeSetting::FourByThree,
        crate::TL_SHAPE_SIXTEEN_BY_NINE => ShapeSetting::SixteenByNine,
        _ => return Err(Failure::invalid_argument()),
    };
    let trim = TrimRange {
        start: optional(wanted.has_trim_start, wanted.trim_start)?,
        end: optional(wanted.has_trim_end, wanted.trim_end)?,
    };
    Ok(ClipSettings {
        field_order,
        shape,
        auto_colour: wanted.auto_colour,
        amount: finite(wanted.amount)?,
        brightness: finite(wanted.brightness)?,
        contrast: finite(wanted.contrast)?,
        warmth: finite(wanted.warmth)?,
        colour: finite(wanted.colour)?,
        trim: (!trim.is_empty()).then_some(trim),
        stabilisation: optional(wanted.has_stabilisation, wanted.stabilisation)?,
        remaster: wanted.remaster,
    })
}

pub(crate) fn output_settings(wanted: &TlOutputSettings) -> Result<OutputSettings, Failure> {
    let codec = match wanted.codec {
        TL_CODEC_HEVC => VideoCodec::Hevc,
        TL_CODEC_H264 => VideoCodec::H264,
        _ => return Err(Failure::invalid_argument()),
    };
    let size = match wanted.size {
        TL_SIZE_ORIGINAL => SizeSetting::Original,
        TL_SIZE_HD720 => SizeSetting::Hd720,
        TL_SIZE_HD1080 => SizeSetting::Hd1080,
        _ => return Err(Failure::invalid_argument()),
    };
    Ok(OutputSettings {
        codec,
        size,
        detail: detail_level(wanted.detail)?,
    })
}
