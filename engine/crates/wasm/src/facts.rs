// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::ChangeKind;
use temperline_core::ClipAnalysis;
use temperline_model::{AudioCodec, ClipInfo, DisplayShape, ScanType};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(getter_with_clone)]
pub struct Facts {
    pub width: u32,
    pub height: u32,
    #[wasm_bindgen(js_name = rateNumerator)]
    pub rate_numerator: u32,
    #[wasm_bindgen(js_name = rateDenominator)]
    pub rate_denominator: u32,
    #[wasm_bindgen(js_name = durationSeconds)]
    pub duration_seconds: f64,
    #[wasm_bindgen(js_name = fieldOrder)]
    pub field_order: String,
    pub shape: String,
    #[wasm_bindgen(js_name = audioCodec)]
    pub audio_codec: Option<String>,
    #[wasm_bindgen(js_name = audioChannels)]
    pub audio_channels: u32,
    #[wasm_bindgen(js_name = audioSampleRate)]
    pub audio_sample_rate: u32,
    #[wasm_bindgen(js_name = colourChanges)]
    pub colour_changes: Vec<String>,
}

fn change_name(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Blacks => "Blacks",
        ChangeKind::Highlights => "Highlights",
        ChangeKind::Shadows => "Shadows",
        ChangeKind::Contrast => "Contrast",
        ChangeKind::Colour => "Colour",
        ChangeKind::Warmth => "Warmth",
        ChangeKind::GreenTint => "Green tint",
        ChangeKind::MagentaTint => "Magenta tint",
    }
}

fn changes(analysis: &ClipAnalysis) -> Vec<String> {
    let middle = analysis.info.duration.seconds() / 2.0;
    analysis
        .colour
        .values_at(middle)
        .changes(100.0)
        .into_iter()
        .map(|change| format!("{} {:+}%", change_name(change.kind), change.percent))
        .collect()
}

impl Facts {
    pub(crate) fn new(analysis: &ClipAnalysis) -> Self {
        let info: &ClipInfo = &analysis.info;
        let codec = |codec| match codec {
            AudioCodec::Ac3 => "ac3",
            AudioCodec::MpegLayer2 => "mp2",
            AudioCodec::Lpcm => "lpcm",
        };
        Self {
            width: info.raster.width as u32,
            height: info.raster.height as u32,
            rate_numerator: info.frame_rate.numerator() as u32,
            rate_denominator: info.frame_rate.denominator() as u32,
            duration_seconds: info.duration.seconds(),
            field_order: match info.scan {
                ScanType::TopFirst => "top",
                ScanType::BottomFirst => "bottom",
                ScanType::Progressive => "progressive",
            }
            .into(),
            shape: match info.shape {
                DisplayShape::FourByThree => "4:3",
                DisplayShape::SixteenByNine => "16:9",
            }
            .into(),
            audio_codec: info.audio.map(|audio| codec(audio.codec).into()),
            audio_channels: info.audio.map_or(0, |audio| u32::from(audio.channels)),
            audio_sample_rate: info.audio.map_or(0, |audio| audio.sample_rate),
            colour_changes: changes(analysis),
        }
    }
}
