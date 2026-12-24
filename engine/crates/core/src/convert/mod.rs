// SPDX-License-Identifier: AGPL-3.0-only

mod audio;
mod filter;
mod mux;
mod pipeline;
mod plan;

use temperline_gpu::{FilterBackend, VideoEngine};
use temperline_model::{ByteSource, Encoder, EncoderInfo, OutputFrame, Rational};
use temperline_mp4::{Sink, verify};

use crate::checkpoint::Chunk;
use crate::{
    Checkpoints, ClipAnalysis, ClipSettings, Control, CoreError, NoCheckpoints, OutputSettings,
    Recording,
};

use filter::{Filter, Resume};
use mux::Muxer;

#[cfg(not(target_arch = "wasm32"))]
pub trait StageSafe: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send> StageSafe for T {}
#[cfg(target_arch = "wasm32")]
pub trait StageSafe {}
#[cfg(target_arch = "wasm32")]
impl<T> StageSafe for T {}

#[derive(Clone, Copy)]
pub struct Conversion<'a> {
    pub recording: &'a Recording,
    pub analysis: &'a ClipAnalysis,
    pub clip: &'a ClipSettings,
    pub output: OutputSettings,
    pub recorded_at_unix_seconds: Option<i64>,
    pub sample_seconds: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub struct Progress<'a> {
    pub frames_done: u64,
    pub frames_total: u64,
    pub frame: &'a OutputFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StageSeconds {
    pub motion: f64,
    pub decode: f64,
    pub filter: f64,
    pub encode: f64,
    pub mux: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversionResult {
    pub frames: u64,
    pub expected_frames: u64,
    pub duration: Rational,
    pub repaired_damage: bool,
    pub audio_channels: Option<u16>,
    pub encoder: EncoderInfo,
    pub seconds: StageSeconds,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn now() -> f64 {
    js_sys::Date::now() / 1_000.0
}

pub(crate) fn timed<T>(total: &mut f64, work: impl FnOnce() -> T) -> T {
    let start = now();
    let result = work();
    *total += now() - start;
    result
}

pub async fn convert<B, E, S>(
    request: Conversion<'_>,
    backend: B,
    encoder: E,
    sink: S,
    control: &Control,
    progress: impl FnMut(Progress<'_>),
) -> Result<(ConversionResult, S), CoreError>
where
    B: FilterBackend + StageSafe,
    B::Image: StageSafe,
    B::Pending: StageSafe,
    E: Encoder,
    S: Sink + ByteSource,
{
    let mut checkpoints = NoCheckpoints;
    convert_checkpointed(
        request,
        backend,
        encoder,
        sink,
        &mut checkpoints,
        control,
        progress,
    )
    .await
}

pub async fn convert_checkpointed<B, E, S, K>(
    request: Conversion<'_>,
    backend: B,
    encoder: E,
    sink: S,
    checkpoints: &mut K,
    control: &Control,
    progress: impl FnMut(Progress<'_>),
) -> Result<(ConversionResult, S), CoreError>
where
    B: FilterBackend + StageSafe,
    B::Image: StageSafe,
    B::Pending: StageSafe,
    E: Encoder,
    S: Sink + ByteSource,
    K: Checkpoints,
{
    control.checkpoint().await?;
    let mut seconds = StageSeconds::default();
    let start = now();
    let plan = plan::Plan::prepare(&request, control).await?;
    seconds.motion = now() - start;
    let mut muxer = Muxer::new(&request, &plan, encoder, sink, checkpoints.chunk_seconds())?;
    let restored = restore(&mut muxer, checkpoints, control).await?;
    let spent = if muxer.is_complete() {
        muxer.drain_audio()?;
        pipeline::Spent {
            encode: muxer.encode_seconds,
            mux: muxer.mux_seconds,
            ..Default::default()
        }
    } else {
        let mut engine = VideoEngine::new(backend, plan.configuration)?;
        let cache = plan.equip(&mut engine);
        let resume = restored.map(|after| Resume::new(after, cache, &plan));
        let filter = Filter::new(engine, request.recording, &plan, resume, control.clone())?;
        pipeline::run(
            filter,
            &mut muxer,
            checkpoints,
            plan.expected_frames,
            control,
            progress,
        )
        .await?
    };
    let damaged = muxer.damaged || spent.damaged;
    let (sink, expectation, encoder) = muxer.finish()?;
    verify(&sink, &expectation)?;
    (seconds.decode, seconds.filter) = (spent.decode, spent.filter);
    (seconds.encode, seconds.mux) = (spent.encode, spent.mux);
    let result = ConversionResult {
        frames: expectation.frames,
        expected_frames: plan.expected_frames,
        duration: expectation.duration,
        repaired_damage: damaged,
        audio_channels: expectation.audio_channels,
        encoder,
        seconds,
    };
    Ok((result, sink))
}

async fn restore<E: Encoder, S: Sink>(
    muxer: &mut Muxer<E, S>,
    checkpoints: &mut impl Checkpoints,
    control: &Control,
) -> Result<Option<Rational>, CoreError> {
    let mut after = None;
    if checkpoints.chunk_seconds().is_none() {
        return Ok(after);
    }
    for number in 0.. {
        control.checkpoint().await?;
        let stored = checkpoints
            .load(number)
            .await
            .map_err(CoreError::Checkpoint)?;
        let Some(chunk) = stored.as_deref().and_then(Chunk::decode) else {
            break;
        };
        after = Some(chunk.resume_after);
        let last = chunk.last;
        muxer.restore(chunk)?;
        if last {
            break;
        }
    }
    Ok(after)
}
