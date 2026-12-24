// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::detect_field_order;
use temperline_colour::{
    ColourDecider, ColourPlan, PlannedShot, SceneCutDetector, SceneHints, ShotBoundary,
    ShotMeasurer, collect_window,
};
use temperline_model::{ClipInfo, FrameSource, Rational, ScanType, VideoFrame};
use temperline_mpeg::demux::TICKS_PER_SECOND;

use crate::sequence::VideoSequence;
use crate::{Control, CoreError, Recording};

const FIELD_POSITIONS: i64 = 6;
const FRAMES_PER_POSITION: usize = 6;
const SHOT_STEP_SECONDS: f64 = 2.0;
const MAXIMUM_SAMPLES: f64 = 240.0;
const PROBES_PER_SHOT: usize = 4;
const SHORTEST_SHOT_SECONDS: f64 = 0.04;

pub type SceneHintSource<'a> = dyn FnMut(&[VideoFrame]) -> SceneHints + 'a;

pub fn no_hints(_: &[VideoFrame]) -> SceneHints {
    SceneHints::default()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipAnalysis {
    pub info: ClipInfo,
    pub colour: ColourPlan,
    pub field_order_confidence: f64,
}

struct Sample {
    time: f64,
    frame: VideoFrame,
}

pub fn inspect(recording: &Recording) -> Result<(ClipInfo, f64), CoreError> {
    let mut info = recording.info().clone();
    let mut frames = Vec::new();
    for index in 0..FIELD_POSITIONS {
        let time = info.duration * Rational::new(index, FIELD_POSITIONS);
        let mut reader = VideoSequence::seeking(recording, time)?;
        for _ in 0..FRAMES_PER_POSITION {
            let Some(frame) = reader.next_frame()? else {
                break;
            };
            frames.push(frame);
        }
    }
    let flag = (info.scan != ScanType::Progressive).then_some(info.scan == ScanType::TopFirst);
    let order = detect_field_order(&frames, flag);
    (info.scan, info.scan_source) = (order.scan, order.source);
    Ok((info, order.confidence))
}

pub async fn analyse(
    recording: &Recording,
    hints: &mut SceneHintSource<'_>,
    control: &Control,
) -> Result<ClipAnalysis, CoreError> {
    control.checkpoint().await?;
    let (info, field_order_confidence) = inspect(recording)?;
    let samples = take_samples(recording, control).await?;
    let colour = plan(recording, samples, hints, control).await?;
    Ok(ClipAnalysis {
        info,
        colour,
        field_order_confidence,
    })
}

fn ticks(seconds: f64) -> Rational {
    Rational::new((seconds * TICKS_PER_SECOND as f64) as i64, TICKS_PER_SECOND)
}

async fn take_samples(recording: &Recording, control: &Control) -> Result<Vec<Sample>, CoreError> {
    let duration = recording.info().duration.seconds();
    let step = SHOT_STEP_SECONDS.max(duration / MAXIMUM_SAMPLES);
    let count = ((duration / step).ceil() as usize).max(1);
    let mut samples = Vec::with_capacity(count);
    for index in 0..count {
        control.checkpoint().await?;
        let time = index as f64 * step;
        if let Some(frame) = VideoSequence::seeking(recording, ticks(time))?.next_frame()? {
            samples.push(Sample { time, frame });
        }
    }
    Ok(samples)
}

async fn plan(
    recording: &Recording,
    samples: Vec<Sample>,
    hints: &mut SceneHintSource<'_>,
    control: &Control,
) -> Result<ColourPlan, CoreError> {
    let (times, frames): (Vec<f64>, Vec<VideoFrame>) = samples
        .into_iter()
        .map(|sample| (sample.time, sample.frame))
        .unzip();
    let ranges = SceneCutDetector::shots(&frames, SceneCutDetector::DEFAULT_THRESHOLD);
    let mut statistics = Vec::with_capacity(ranges.len());
    let mut boundaries = Vec::with_capacity(ranges.len());
    for range in &ranges {
        control.checkpoint().await?;
        let shot = &frames[range.clone()];
        let stride = (shot.len() / PROBES_PER_SHOT).max(1);
        let probes: Vec<VideoFrame> = shot
            .iter()
            .step_by(stride)
            .take(PROBES_PER_SHOT)
            .cloned()
            .collect();
        statistics.push(ShotMeasurer::measure(shot, &hints(&probes)));
        boundaries.push(match range.start.checked_sub(1) {
            Some(before) => boundary(recording, times[before], times[range.start])?,
            None => ShotBoundary {
                start: times[0],
                continuous: false,
            },
        });
    }
    let duration = recording.info().duration.seconds();
    let shots = ColourDecider::corrections(&statistics)
        .into_iter()
        .zip(&boundaries)
        .enumerate()
        .map(|(index, (correction, boundary))| {
            let end = boundaries
                .get(index + 1)
                .map_or(duration, |next| next.start);
            PlannedShot {
                start: boundary.start,
                duration: (end - boundary.start).max(SHORTEST_SHOT_SECONDS),
                correction,
                continuous: boundary.continuous,
            }
        })
        .collect();
    Ok(ColourPlan::new(shots))
}

fn boundary(recording: &Recording, earlier: f64, later: f64) -> Result<ShotBoundary, CoreError> {
    let mut reader = VideoSequence::seeking(recording, ticks(earlier))?;
    let window = collect_window(
        std::iter::from_fn(|| reader.next_frame().transpose()),
        earlier,
        later,
    )?;
    Ok(ShotBoundary::between_frames(earlier, later, &window))
}
