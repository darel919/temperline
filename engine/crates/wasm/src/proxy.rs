// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::sync::Arc;

use temperline_core::{Player, PlayerSettings, Recording, StoredMotion, Watched, side_by_side};
use temperline_gpu::EngineError;
use temperline_model::{OutputFrame, Rational};
use temperline_wgpu::WgpuBackend;
use wasm_bindgen::prelude::*;

use crate::backend::{FilterPath, Filters};
use crate::bridge::JsSource;
use crate::failed;
use crate::io::FileSource;
use crate::session::Session;
use crate::settings::{ClipOptions, OutputOptions};

type Backends = Box<dyn FnMut() -> Result<WgpuBackend, EngineError>>;

#[wasm_bindgen]
pub struct ProxyFrame {
    pub width: u32,
    pub height: u32,
    pub seconds: f64,
    nv12: Vec<u8>,
}

#[wasm_bindgen]
impl ProxyFrame {
    #[wasm_bindgen(js_name = takeData)]
    pub fn take_data(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.nv12)
    }
}

#[wasm_bindgen]
pub struct Proxy {
    player: Player<WgpuBackend, Backends>,
    source: Arc<Watched<FileSource>>,
    before: Option<OutputFrame>,
    after: VecDeque<OutputFrame>,
    ended: bool,
}

#[wasm_bindgen]
impl Proxy {
    #[wasm_bindgen(js_name = nextFrame)]
    pub async fn next_frame(&mut self) -> Result<Option<ProxyFrame>, JsError> {
        while self.after.is_empty() && !self.ended {
            let stepped = self.player.step().await;
            if let Some(failure) = self.source.take_failure() {
                return Err(failed(failure));
            }
            let step = stepped.map_err(|error| {
                Filters::forget();
                failed(error)
            })?;
            self.before = step.before.or(self.before.take());
            self.after.extend(step.after);
            self.ended = step.ended;
        }
        let (Some(before), Some(after)) = (&self.before, self.after.pop_front()) else {
            return Ok(None);
        };
        let picture = side_by_side(before, &after).ok_or_else(|| failed("unusable picture"))?;
        Ok(Some(ProxyFrame {
            width: picture.size.width as u32,
            height: picture.size.height as u32,
            seconds: after.time.seconds(),
            nv12: picture.nv12,
        }))
    }
}

#[wasm_bindgen]
impl Session {
    pub async fn proxy(
        &self,
        source: JsSource,
        clip: ClipOptions,
        output: OutputOptions,
        path: Option<FilterPath>,
    ) -> Result<Option<Proxy>, JsError> {
        let Filters::Gpu(device) = Filters::shared(path).await else {
            return Ok(None);
        };
        let analysis = self.analysis(&Default::default()).await;
        self.check_source()?;
        let analysis = analysis.map_err(failed)?;
        let settings = clip.settings();
        let source = Arc::new(Watched::new(FileSource(source)));
        let recording = Recording::open(vec![source.clone()]).map_err(failed)?;
        let backends: Backends = Box::new(move || Ok(device.backend()));
        let mut player = Player::new(recording, backends);
        let configured = player
            .configure(PlayerSettings {
                analysis: &analysis,
                clip: &settings,
                output: output.settings(),
                full_quality: false,
            })
            .map_err(failed)?;
        if configured.needs_motion {
            let motion = self.motion(&settings).await;
            self.check_source()?;
            let motion = motion.map_err(failed)?.as_ref().clone();
            let info = settings.applied(&analysis.info);
            player.set_motion(Arc::new(StoredMotion::new(&info, motion)));
        }
        player.start(Rational::ZERO).map_err(failed)?;
        Ok(Some(Proxy {
            player,
            source,
            before: None,
            after: VecDeque::new(),
            ended: false,
        }))
    }
}
