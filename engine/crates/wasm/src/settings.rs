// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::stabilisation::StabilisationPlan;
use temperline_analysis::{SizeSetting, TrimRange};
use temperline_core::{ClipSettings, FieldOrderSetting, OutputSettings, ShapeSetting};
use temperline_gpu::DetailLevel;
use temperline_model::VideoCodec;
use wasm_bindgen::prelude::*;

const PERCENT: f64 = 100.0;

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct ClipOptions {
    settings: ClipSettings,
}

#[wasm_bindgen]
impl ClipOptions {
    #[wasm_bindgen(constructor)]
    pub fn new(auto_colour: bool, remaster: bool, stabilise: bool) -> Self {
        Self {
            settings: ClipSettings {
                auto_colour,
                remaster,
                stabilisation: stabilise.then_some(StabilisationPlan::DEFAULT_STRENGTH),
                ..ClipSettings::default()
            },
        }
    }

    #[wasm_bindgen(js_name = setLook)]
    pub fn set_look(
        &mut self,
        amount: f64,
        brightness: f64,
        contrast: f64,
        warmth: f64,
        colour: f64,
    ) {
        self.settings.amount = amount * PERCENT;
        self.settings.brightness = brightness;
        self.settings.contrast = contrast;
        self.settings.warmth = warmth;
        self.settings.colour = colour;
    }

    #[wasm_bindgen(js_name = setFieldOrder)]
    pub fn set_field_order(&mut self, value: &str) {
        self.settings.field_order = match value {
            "top" => FieldOrderSetting::TopFirst,
            "bottom" => FieldOrderSetting::BottomFirst,
            _ => FieldOrderSetting::Automatic,
        };
    }

    #[wasm_bindgen(js_name = setShape)]
    pub fn set_shape(&mut self, value: &str) {
        self.settings.shape = match value {
            "4:3" => ShapeSetting::FourByThree,
            "16:9" => ShapeSetting::SixteenByNine,
            _ => ShapeSetting::Automatic,
        };
    }

    #[wasm_bindgen(js_name = setTrim)]
    pub fn set_trim(&mut self, start: f64, end: f64) {
        self.settings.trim = Some(TrimRange {
            start: Some(start),
            end: Some(end),
        });
    }
}

impl ClipOptions {
    pub(crate) fn settings(&self) -> ClipSettings {
        self.settings
    }
}

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct OutputOptions {
    settings: OutputSettings,
}

#[wasm_bindgen]
impl OutputOptions {
    #[wasm_bindgen(constructor)]
    pub fn new(hevc: bool, hd720: bool, detail: bool) -> Self {
        Self {
            settings: OutputSettings {
                codec: if hevc {
                    VideoCodec::Hevc
                } else {
                    VideoCodec::H264
                },
                size: if hd720 {
                    SizeSetting::Hd720
                } else {
                    SizeSetting::Original
                },
                detail: if detail {
                    DetailLevel::Natural
                } else {
                    DetailLevel::Off
                },
            },
        }
    }
}

impl OutputOptions {
    pub(crate) fn settings(&self) -> OutputSettings {
        self.settings
    }
}
