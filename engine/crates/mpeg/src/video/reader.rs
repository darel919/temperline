// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_model::{ByteSource, FrameSource, MediaError, VideoFrame};

use super::clock::Clock;
use super::decoder::VideoDecoder;
use super::stream::ElementaryStream;

pub struct VideoReader {
    stream: ElementaryStream,
    decoder: VideoDecoder,
    clock: Clock,
    finished: bool,
}

impl VideoReader {
    pub fn new(source: Arc<dyn ByteSource>) -> Result<Self, MediaError> {
        Self::starting_at(source, 0, None)
    }

    pub fn starting_at(
        source: Arc<dyn ByteSource>,
        position: u64,
        origin: Option<i64>,
    ) -> Result<Self, MediaError> {
        if source.is_empty() {
            return Err(MediaError::Unreadable);
        }
        Ok(Self {
            stream: ElementaryStream::new(source, position),
            decoder: VideoDecoder::default(),
            clock: Clock::new(origin),
            finished: false,
        })
    }
}

impl FrameSource for VideoReader {
    fn next_frame(&mut self) -> Result<Option<VideoFrame>, MediaError> {
        loop {
            if let Some(decoded) = self.decoder.take_frame() {
                return Ok(Some(
                    self.clock
                        .stamp(decoded, self.decoder.sequence.frame_rate()),
                ));
            }
            if self.finished {
                return Ok(None);
            }
            match self.stream.next_unit()? {
                Some(unit) => self.decoder.consume(unit.code, unit.body, unit.pts)?,
                None => {
                    self.decoder.flush()?;
                    self.finished = true;
                }
            }
        }
    }
}
