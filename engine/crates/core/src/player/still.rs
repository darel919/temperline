// SPDX-License-Identifier: AGPL-3.0-only

use temperline_gpu::FilterBackend;
use temperline_model::{FrameSource, OutputFrame, Rational};

use super::Still;
use super::engines::Engines;
use crate::sequence::VideoSequence;
use crate::{CoreError, Recording};

pub(super) async fn render<B: FilterBackend>(
    recording: &Recording,
    engines: &mut Engines<B>,
    time: Rational,
    period: Rational,
) -> Result<Still, CoreError> {
    let engine = engines.paused();
    engine.reset();
    let mut video = VideoSequence::seeking(recording, time)?;
    let mut at_time = None;
    let mut last = None;
    let mut after: Option<OutputFrame> = None;
    let reached = |frame: &Option<OutputFrame>| frame.as_ref().is_some_and(|f| f.time >= time);
    while !reached(&after) {
        let Some(frame) = video.next_frame()? else {
            break;
        };
        after = engine
            .process(&frame, period, Some(time))
            .await?
            .pop()
            .or(after);
        if at_time.is_none() && frame.presentation_time >= time {
            at_time = Some(frame.clone());
        }
        last = Some(frame);
    }
    if !reached(&after) {
        after = engine.finish(Some(time)).await?.pop().or(after);
    }
    let before = match at_time.or(last) {
        Some(frame) => Some(engines.original.render_original(&frame).await?),
        None => None,
    };
    Ok(Still { before, after })
}
