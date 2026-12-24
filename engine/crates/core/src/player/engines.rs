// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::{Arc, Mutex, PoisonError};

use temperline_analysis::stabilisation::StabilisationPlan;
use temperline_analysis::{SizeSetting, output_size};
use temperline_colour::ColourTableCache;
use temperline_gpu::{DetailLevel, EngineConfiguration, EngineError, FilterBackend, VideoEngine};
use temperline_model::ClipInfo;

use super::PlayerSettings;
use crate::CoreError;

pub(super) struct Shared {
    pub colour: Arc<Mutex<ColourTableCache>>,
    pub stabilisation: Arc<Mutex<StabilisationPlan>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Wanted {
    playing: EngineConfiguration,
    still: Option<EngineConfiguration>,
}

impl Wanted {
    pub(super) fn new(info: &ClipInfo, settings: &PlayerSettings<'_>) -> Self {
        let configuration = |full_quality: bool| EngineConfiguration {
            source: info.raster,
            output: output_size(
                info.raster,
                info.shape,
                if full_quality {
                    settings.output.size
                } else {
                    SizeSetting::Original
                },
            ),
            scan: info.scan,
            ten_bit: false,
            detail: settings.output.detail,
            draft: !full_quality,
            remaster: settings.clip.remaster,
        };
        let still = settings.clip.remaster && !settings.full_quality;
        Self {
            playing: configuration(settings.full_quality),
            still: still.then(|| configuration(true)),
        }
    }
}

pub(super) struct Engines<B: FilterBackend> {
    pub wanted: Wanted,
    pub failed: bool,
    pub playing: VideoEngine<B>,
    still: Option<VideoEngine<B>>,
    pub original: VideoEngine<B>,
}

impl<B: FilterBackend> Engines<B> {
    pub(super) fn new(
        wanted: Wanted,
        backend: &mut impl FnMut() -> Result<B, EngineError>,
        shared: &Shared,
    ) -> Result<Self, EngineError> {
        let playing = equipped(backend()?, wanted.playing, shared)?;
        let still = match wanted.still {
            Some(configuration) => Some(equipped(backend()?, configuration, shared)?),
            None => None,
        };
        let plain = EngineConfiguration {
            detail: DetailLevel::Off,
            remaster: false,
            ..wanted.playing
        };
        Ok(Self {
            wanted,
            failed: false,
            playing,
            still,
            original: VideoEngine::new(backend()?, plain)?,
        })
    }

    pub(super) fn noting<T>(&mut self, outcome: Result<T, CoreError>) -> Result<T, CoreError> {
        self.failed |= matches!(outcome, Err(CoreError::Engine(_)));
        outcome
    }

    pub(super) fn paused(&mut self) -> &mut VideoEngine<B> {
        self.still.as_mut().unwrap_or(&mut self.playing)
    }
}

fn equipped<B: FilterBackend>(
    backend: B,
    configuration: EngineConfiguration,
    shared: &Shared,
) -> Result<VideoEngine<B>, EngineError> {
    let mut engine = VideoEngine::new(backend, configuration)?;
    let colour = shared.colour.clone();
    engine.set_colour(Box::new(move |time| {
        colour
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .table(time)
            .clone()
    }));
    let stabilisation = shared.stabilisation.clone();
    engine.set_stabilisation(Box::new(move |time| {
        stabilisation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .correction(time.seconds())
    }));
    Ok(engine)
}
