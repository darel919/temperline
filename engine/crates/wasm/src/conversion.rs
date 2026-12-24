// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use js_sys::Function;
use temperline_core::{Conversion, ConversionResult, convert_checkpointed};
use temperline_gpu::{CpuBackend, FilterBackend};
use wasm_bindgen::prelude::*;

use crate::backend::{FilterPath, Filters};
use crate::bridge::{JsCheckpoints, JsEncoder, JsSink};
use crate::checkpoints::WebCheckpoints;
use crate::control::JobControl;
use crate::encoder::WebEncoder;
use crate::failed;
use crate::io::FileSink;
use crate::session::Session;
use crate::settings::{ClipOptions, OutputOptions};

#[wasm_bindgen]
pub struct ConversionSummary {
    pub path: FilterPath,
    pub frames: u32,
    #[wasm_bindgen(js_name = repairedDamage)]
    pub repaired_damage: bool,
    #[wasm_bindgen(js_name = decodeSeconds)]
    pub decode_seconds: f64,
    #[wasm_bindgen(js_name = filterSeconds)]
    pub filter_seconds: f64,
    #[wasm_bindgen(js_name = encodeSeconds)]
    pub encode_seconds: f64,
    #[wasm_bindgen(js_name = muxSeconds)]
    pub mux_seconds: f64,
}

struct Job<'a> {
    request: Conversion<'a>,
    encoder: WebEncoder,
    sink: FileSink,
    checkpoints: WebCheckpoints,
    control: &'a JobControl,
    progress: &'a Function,
}

impl Job<'_> {
    async fn run<B: FilterBackend>(self, backend: B) -> Result<ConversionResult, JsError> {
        let Job {
            request,
            encoder,
            sink,
            mut checkpoints,
            control,
            progress,
        } = self;
        let report = |update: temperline_core::Progress<'_>| {
            let done = JsValue::from_f64(update.frames_done as f64);
            let total = JsValue::from_f64(update.frames_total as f64);
            if progress.call2(&JsValue::NULL, &done, &total).is_err() {
                control.core().cancel();
            }
        };
        let (result, _) = convert_checkpointed(
            request,
            backend,
            encoder,
            sink,
            &mut checkpoints,
            control.core(),
            report,
        )
        .await
        .map_err(failed)?;
        Ok(result)
    }
}

#[wasm_bindgen]
pub struct ConversionRequest {
    clip: ClipOptions,
    output: OutputOptions,
    recorded_at: Option<f64>,
    sample_seconds: Option<u32>,
    path: Option<FilterPath>,
}

#[wasm_bindgen]
impl ConversionRequest {
    #[wasm_bindgen(constructor)]
    pub fn new(clip: &ClipOptions, output: &OutputOptions) -> Self {
        Self {
            clip: *clip,
            output: *output,
            recorded_at: None,
            sample_seconds: None,
            path: None,
        }
    }

    #[wasm_bindgen(js_name = setRecordedAt)]
    pub fn set_recorded_at(&mut self, unix_seconds: f64) {
        self.recorded_at = Some(unix_seconds);
    }

    #[wasm_bindgen(js_name = setSampleSeconds)]
    pub fn set_sample_seconds(&mut self, seconds: u32) {
        self.sample_seconds = Some(seconds);
    }

    #[wasm_bindgen(js_name = forcePath)]
    pub fn force_path(&mut self, path: FilterPath) {
        self.path = Some(path);
    }
}

#[wasm_bindgen]
impl Session {
    pub async fn convert(
        &self,
        request: ConversionRequest,
        encoder: JsEncoder,
        sink: JsSink,
        checkpoints: Option<JsCheckpoints>,
        control: JobControl,
        progress: Function,
    ) -> Result<ConversionSummary, JsError> {
        let analysed = self.analysis(control.core()).await;
        self.check_source()?;
        let analysis = analysed.map_err(failed)?;
        let filters = Filters::shared(request.path).await;
        let path = filters.path();
        let settings = request.clip.settings();
        let eight_bit_frames = Arc::new(AtomicBool::new(false));
        let job = Job {
            request: Conversion {
                recording: &self.recording,
                analysis: &analysis,
                clip: &settings,
                output: request.output.settings(),
                recorded_at_unix_seconds: request.recorded_at.map(|seconds| seconds as i64),
                sample_seconds: request.sample_seconds,
            },
            encoder: WebEncoder::new(encoder, eight_bit_frames.clone()),
            sink: FileSink(sink),
            checkpoints: WebCheckpoints(checkpoints),
            control: &control,
            progress: &progress,
        };
        let outcome = match filters {
            Filters::Gpu(device) => {
                let mut backend = device.backend();
                backend.narrow_to_eight_bit_when(eight_bit_frames);
                job.run(backend).await
            }
            Filters::Cpu => job.run(CpuBackend::new()).await,
        };
        self.check_source()?;
        let result = outcome.inspect_err(|_| Filters::forget())?;
        Ok(ConversionSummary {
            path,
            frames: result.frames as u32,
            repaired_damage: result.repaired_damage,
            decode_seconds: result.seconds.decode,
            filter_seconds: result.seconds.filter,
            encode_seconds: result.seconds.encode,
            mux_seconds: result.seconds.mux,
        })
    }
}
