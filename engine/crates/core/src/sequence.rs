// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{AudioPacket, FrameSource, MediaError, Rational, VideoFrame};
use temperline_mp4::AudioReader;
use temperline_mpeg::video::VideoReader;

use crate::recording::{Part, Recording};

#[derive(Clone, Copy)]
enum Access {
    Whole,
    Seek(Rational),
}

type Reader = Box<dyn FrameSource + Send>;

pub(crate) struct VideoSequence {
    recording: Recording,
    index: usize,
    reader: Reader,
}

impl VideoSequence {
    pub(crate) fn whole(recording: &Recording) -> Result<Self, MediaError> {
        Self::open(recording, 0, Access::Whole)
    }

    pub(crate) fn seeking(recording: &Recording, time: Rational) -> Result<Self, MediaError> {
        Self::open(recording, recording.part_at(time), Access::Seek(time))
    }

    fn open(recording: &Recording, index: usize, access: Access) -> Result<Self, MediaError> {
        let part = recording.parts.get(index).ok_or(MediaError::Unreadable)?;
        Ok(Self {
            recording: recording.clone(),
            index,
            reader: reader(part, access)?,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn whole(part: &Part) -> Result<Reader, MediaError> {
    use temperline_mpeg::video::ParallelVideoReader;

    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    Ok(Box::new(ParallelVideoReader::starting_at(
        part.source.clone(),
        0,
        Some(part.origin),
        threads,
    )?))
}

#[cfg(target_arch = "wasm32")]
fn whole(part: &Part) -> Result<Reader, MediaError> {
    Ok(Box::new(VideoReader::starting_at(
        part.source.clone(),
        0,
        Some(part.origin),
    )?))
}

fn reader(part: &Part, access: Access) -> Result<Reader, MediaError> {
    match access {
        Access::Whole => whole(part),
        Access::Seek(time) => {
            let position = part.position(time);
            Ok(Box::new(VideoReader::starting_at(
                part.source.clone(),
                position,
                Some(part.origin),
            )?))
        }
    }
}

impl FrameSource for VideoSequence {
    fn next_frame(&mut self) -> Result<Option<VideoFrame>, MediaError> {
        loop {
            let offset = self.recording.parts[self.index].offset;
            if let Some(mut frame) = self.reader.next_frame()? {
                frame.presentation_time = frame.presentation_time + offset;
                return Ok(Some(frame));
            }
            let Some(next) = self.recording.parts.get(self.index + 1) else {
                return Ok(None);
            };
            self.reader = whole(next)?;
            self.index += 1;
        }
    }
}

pub(crate) struct AudioSequence {
    recording: Recording,
    index: usize,
    reader: AudioReader,
}

impl AudioSequence {
    pub(crate) fn new(recording: &Recording) -> Result<Self, MediaError> {
        let first = recording.parts.first().ok_or(MediaError::Unreadable)?;
        Ok(Self {
            recording: recording.clone(),
            index: 0,
            reader: AudioReader::new(first.source.clone())?,
        })
    }

    pub(crate) fn seeking(recording: &Recording, time: Rational) -> Result<Self, MediaError> {
        let index = recording.part_at(time);
        let part = recording.parts.get(index).ok_or(MediaError::Unreadable)?;
        let position = if time > part.offset {
            part.position(time)
        } else {
            0
        };
        Ok(Self {
            recording: recording.clone(),
            index,
            reader: AudioReader::seeking(part.source.clone(), position)?,
        })
    }

    pub(crate) fn next_packet(&mut self) -> Result<Option<AudioPacket>, MediaError> {
        loop {
            let offset = self.recording.parts[self.index].offset;
            if let Some(mut packet) = self.reader.next_packet()? {
                packet.time = packet.time + offset;
                if packet.end() > offset && packet.end() > Rational::ZERO {
                    return Ok(Some(packet));
                }
                continue;
            }
            let Some(next) = self.recording.parts.get(self.index + 1) else {
                return Ok(None);
            };
            self.reader = AudioReader::new(next.source.clone())?;
            self.index += 1;
        }
    }
}
