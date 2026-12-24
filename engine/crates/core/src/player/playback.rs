// SPDX-License-Identifier: AGPL-3.0-only

use temperline_gpu::FilterBackend;
use temperline_model::{AudioPacket, FrameSource, Rational};

use super::Step;
use super::engines::Engines;
use crate::sequence::{AudioSequence, VideoSequence};
use crate::{CoreError, Recording};

pub(super) struct Playback {
    start: Rational,
    video: VideoSequence,
    audio: Option<AudioSequence>,
    held: Option<AudioPacket>,
    ended: bool,
}

impl Playback {
    pub(super) fn new(recording: &Recording, start: Rational) -> Result<Self, CoreError> {
        let audio = recording
            .info()
            .audio
            .map(|_| AudioSequence::seeking(recording, start))
            .transpose()?;
        Ok(Self {
            start,
            video: VideoSequence::seeking(recording, start)?,
            audio,
            held: None,
            ended: false,
        })
    }

    pub(super) async fn step<B: FilterBackend>(
        &mut self,
        engines: &mut Engines<B>,
        period: Rational,
    ) -> Result<Step, CoreError> {
        while !self.ended {
            let Some(frame) = self.video.next_frame()? else {
                self.ended = true;
                return Ok(Step {
                    before: None,
                    after: engines.playing.finish(None).await?,
                    ended: true,
                });
            };
            if frame.presentation_time < self.start {
                continue;
            }
            let after = engines.playing.process(&frame, period, None).await?;
            let before = engines.original.render_original(&frame).await?;
            return Ok(Step {
                before: Some(before),
                after,
                ended: false,
            });
        }
        Ok(Step {
            before: None,
            after: Vec::new(),
            ended: true,
        })
    }

    pub(super) fn next_audio(&mut self, until: Rational) -> Result<Option<AudioPacket>, CoreError> {
        let Some(audio) = &mut self.audio else {
            return Ok(None);
        };
        loop {
            let packet = match self.held.take() {
                Some(packet) => packet,
                None => match audio.next_packet()? {
                    Some(packet) => packet,
                    None => return Ok(None),
                },
            };
            if packet.time < self.start {
                continue;
            }
            if packet.time > until {
                self.held = Some(packet);
                return Ok(None);
            }
            return Ok(Some(packet));
        }
    }
}
