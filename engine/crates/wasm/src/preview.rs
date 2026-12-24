// SPDX-License-Identifier: AGPL-3.0-only

use temperline_core::{Control, PreviewRequest, render_preview};
use temperline_gpu::CpuBackend;
use temperline_model::{OutputFrame, Rational};
use wasm_bindgen::prelude::*;

use crate::backend::{FilterPath, Filters};
use crate::failed;
use crate::session::Session;
use crate::settings::{ClipOptions, OutputOptions};

const TICKS_PER_SECOND: f64 = 90_000.0;

#[wasm_bindgen(getter_with_clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub luma: Vec<u8>,
    pub chroma: Vec<u8>,
}

impl From<OutputFrame> for Picture {
    fn from(frame: OutputFrame) -> Self {
        Self {
            width: frame.size.width as u32,
            height: frame.size.height as u32,
            luma: frame.luma,
            chroma: frame.chroma,
        }
    }
}

#[wasm_bindgen]
pub struct PreviewPictures {
    before: Option<Picture>,
    after: Option<Picture>,
}

#[wasm_bindgen]
impl PreviewPictures {
    #[wasm_bindgen(js_name = takeBefore)]
    pub fn take_before(&mut self) -> Option<Picture> {
        self.before.take()
    }

    #[wasm_bindgen(js_name = takeAfter)]
    pub fn take_after(&mut self) -> Option<Picture> {
        self.after.take()
    }
}

#[wasm_bindgen]
impl Session {
    pub async fn preview(
        &self,
        clip: ClipOptions,
        output: OutputOptions,
        at_seconds: f64,
        full_quality: bool,
        path: Option<FilterPath>,
    ) -> Result<PreviewPictures, JsError> {
        let control = Control::new();
        let analysis = self.analysis(&control).await.map_err(failed)?;
        let settings = clip.settings();
        let plan = match settings.stabilisation {
            Some(strength) => Some(self.motion(&settings).await.map_err(failed)?.plan(strength)),
            None => None,
        };
        let request = PreviewRequest {
            recording: &self.recording,
            analysis: &analysis,
            clip: &settings,
            output: output.settings(),
            stabilisation: plan.as_ref(),
            full_quality,
            time: Rational::new(
                (at_seconds * TICKS_PER_SECOND) as i64,
                TICKS_PER_SECOND as i64,
            ),
        };
        let rendered = match Filters::shared(path).await {
            Filters::Gpu(device) => render_preview(request, || device.backend()).await,
            Filters::Cpu => render_preview(request, CpuBackend::new).await,
        };
        self.check_source()?;
        let preview = rendered.map_err(|error| {
            Filters::forget();
            failed(error)
        })?;
        Ok(PreviewPictures {
            before: Some(preview.before.into()),
            after: Some(preview.after.into()),
        })
    }
}
