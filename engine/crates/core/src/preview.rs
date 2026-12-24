// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::{Mutex, PoisonError};

use temperline_analysis::stabilisation::StabilisationPlan;
use temperline_analysis::{SizeSetting, output_size};
use temperline_colour::ColourTableCache;
use temperline_gpu::{DetailLevel, EngineConfiguration, FilterBackend, VideoEngine};
use temperline_model::{FrameSource, OutputFrame, Rational, ScanType, VideoFrame};

use crate::sequence::VideoSequence;
use crate::{ClipAnalysis, ClipSettings, CoreError, OutputSettings, Recording};

const CONTEXT_SECONDS: (i64, i64) = (2, 5);

#[derive(Clone, Copy)]
pub struct PreviewRequest<'a> {
    pub recording: &'a Recording,
    pub analysis: &'a ClipAnalysis,
    pub clip: &'a ClipSettings,
    pub output: OutputSettings,
    pub stabilisation: Option<&'a StabilisationPlan>,
    pub full_quality: bool,
    pub time: Rational,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub before: OutputFrame,
    pub after: OutputFrame,
}

pub async fn render_preview<B: FilterBackend>(
    request: PreviewRequest<'_>,
    mut backend: impl FnMut() -> B,
) -> Result<Preview, CoreError> {
    let configuration = configuration(&request);
    let before = before(&request, configuration, backend()).await?;
    let after = after(&request, configuration, backend()).await?;
    Ok(Preview { before, after })
}

fn configuration(request: &PreviewRequest<'_>) -> EngineConfiguration {
    let info = request.clip.applied(&request.analysis.info);
    let size = if request.full_quality {
        request.output.size
    } else {
        SizeSetting::Original
    };
    EngineConfiguration {
        source: info.raster,
        output: output_size(info.raster, info.shape, size),
        scan: info.scan,
        ten_bit: false,
        detail: request.output.detail,
        draft: !request.full_quality,
        remaster: request.clip.remaster,
    }
}

fn frame_period(request: &PreviewRequest<'_>) -> Rational {
    let rate = request.analysis.info.frame_rate;
    Rational::new(rate.denominator(), rate.numerator())
}

fn reaching(
    video: &mut VideoSequence,
    end: Rational,
    period: Rational,
) -> Result<Option<VideoFrame>, CoreError> {
    let mut last = None;
    while let Some(frame) = video.next_frame()? {
        let reached = frame.presentation_time + period > end;
        last = Some(frame);
        if reached {
            break;
        }
    }
    Ok(last)
}

async fn before<B: FilterBackend>(
    request: &PreviewRequest<'_>,
    configuration: EngineConfiguration,
    backend: B,
) -> Result<OutputFrame, CoreError> {
    let plain = EngineConfiguration {
        detail: DetailLevel::Off,
        draft: true,
        remaster: false,
        ..configuration
    };
    let mut video = VideoSequence::seeking(request.recording, request.time)?;
    let frame =
        reaching(&mut video, request.time, frame_period(request))?.ok_or(CoreError::NoFrames)?;
    Ok(VideoEngine::new(backend, plain)?
        .render_original(&frame)
        .await?)
}

fn equipped<B: FilterBackend>(
    request: &PreviewRequest<'_>,
    configuration: EngineConfiguration,
    backend: B,
) -> Result<VideoEngine<B>, CoreError> {
    let mut engine = VideoEngine::new(backend, configuration)?;
    let manual = request.clip.manual_adjustment();
    let cache = Mutex::new(ColourTableCache::new(
        request.analysis.colour.clone(),
        manual,
    ));
    engine.set_colour(Box::new(move |time| {
        cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .table(time)
            .clone()
    }));
    if let Some(plan) = request.stabilisation.cloned() {
        engine.set_stabilisation(Box::new(move |time| plan.correction(time.seconds())));
    }
    Ok(engine)
}

async fn after<B: FilterBackend>(
    request: &PreviewRequest<'_>,
    configuration: EngineConfiguration,
    backend: B,
) -> Result<OutputFrame, CoreError> {
    let period = frame_period(request);
    let progressive = configuration.scan == ScanType::Progressive;
    let step = if progressive {
        period
    } else {
        period * Rational::new(1, 2)
    };
    let context = if request.full_quality && !progressive {
        Rational::new(CONTEXT_SECONDS.0, CONTEXT_SECONDS.1)
    } else {
        Rational::ZERO
    };
    let mut engine = equipped(request, configuration, backend)?;
    let mut video = VideoSequence::seeking(request.recording, request.time - context)?;
    let mut next = reaching(&mut video, request.time - context, period)?;
    let mut latest = None;
    while let Some(frame) = next {
        for output in engine.process(&frame, period, None).await? {
            if output.time + step > request.time {
                return Ok(output);
            }
            latest = Some(output);
        }
        next = video.next_frame()?;
    }
    let mut rest = engine.finish(None).await?;
    let found = rest
        .iter()
        .position(|output| output.time + step > request.time);
    match found {
        Some(index) => Ok(rest.swap_remove(index)),
        None => rest.pop().or(latest).ok_or(CoreError::NoFrames),
    }
}
