// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::PoisonError;

use temperline_analysis::TrimWindow;
use temperline_gpu::{FilterBackend, VideoEngine};
use temperline_model::{FrameSource, OutputFrame, Rational, ScanType, VideoFrame};

use super::now;
use super::plan::{ColourCache, Plan};
use crate::sequence::VideoSequence;
use crate::{Control, CoreError, Recording};

pub(crate) struct Resume {
    after: Rational,
    warm_from: Rational,
    colour: ColourCache,
    fields: i64,
}

impl Resume {
    pub(crate) fn new(after: Rational, colour: ColourCache, plan: &Plan) -> Self {
        let progressive = plan.configuration.scan == ScanType::Progressive;
        Self {
            after,
            warm_from: after - Rational::new(1, 2),
            colour,
            fields: if progressive { 1 } else { 2 },
        }
    }

    fn replay_colour(&self, time: Rational, frame_period: Rational) {
        let mut cache = self.colour.lock().unwrap_or_else(PoisonError::into_inner);
        for order in 0..self.fields {
            cache.table(time + frame_period * Rational::new(order, self.fields));
        }
    }
}

pub(crate) struct Filtered {
    pub frames: Vec<OutputFrame>,
    pub decode: f64,
    pub filter: f64,
    pub damaged: bool,
}

pub(crate) struct Filter<B: FilterBackend> {
    engine: VideoEngine<B>,
    video: VideoSequence,
    window: TrimWindow,
    frame_period: Rational,
    resume: Option<Resume>,
    control: Control,
    finished: bool,
}

impl<B: FilterBackend> Filter<B> {
    pub(crate) fn new(
        engine: VideoEngine<B>,
        recording: &Recording,
        plan: &Plan,
        resume: Option<Resume>,
        control: Control,
    ) -> Result<Self, CoreError> {
        Ok(Self {
            engine,
            video: VideoSequence::whole(recording)?,
            window: plan.window,
            frame_period: plan.frame_period,
            resume,
            control,
            finished: false,
        })
    }

    pub(crate) async fn next(&mut self) -> Result<Option<Filtered>, CoreError> {
        let mut batch = Filtered {
            frames: Vec::new(),
            decode: 0.0,
            filter: 0.0,
            damaged: false,
        };
        while !self.finished && batch.frames.is_empty() {
            let start = now();
            let next = self.next_wanted(&mut batch.damaged).await?;
            batch.decode += now() - start;
            let start = now();
            let mut frames = match next {
                Some(frame) => self.engine.process(&frame, self.frame_period, None).await?,
                None => {
                    self.finished = true;
                    self.engine.finish(None).await?
                }
            };
            batch.filter += now() - start;
            frames.retain(|frame| {
                self.window.contains(frame.time)
                    && self
                        .resume
                        .as_ref()
                        .is_none_or(|resume| frame.time > resume.after)
            });
            batch.frames = frames;
        }
        Ok((!batch.frames.is_empty()).then_some(batch))
    }

    async fn next_wanted(&mut self, damaged: &mut bool) -> Result<Option<VideoFrame>, CoreError> {
        let margin = Rational::new(1, 2);
        loop {
            self.control.checkpoint().await?;
            let Some(frame) = self.video.next_frame()? else {
                break;
            };
            let time = frame.presentation_time;
            if self.window.is_past(time, margin) {
                break;
            }
            if self.window.is_before(time, margin) {
                continue;
            }
            if self.window.contains(time) {
                if frame.repeat_first_field {
                    return Err(CoreError::UnsupportedFilmCadence);
                }
                *damaged |= frame.is_damaged;
            }
            if let Some(resume) = &self.resume
                && time < resume.warm_from
            {
                resume.replay_colour(time, self.frame_period);
                continue;
            }
            return Ok(Some(frame));
        }
        Ok(None)
    }
}
