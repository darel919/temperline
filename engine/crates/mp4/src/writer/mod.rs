// SPDX-License-Identifier: AGPL-3.0-only

mod audio;
mod bytes;
mod date;
pub(crate) mod entries;
mod moov;
mod sink;
mod table;
mod video;

use std::collections::VecDeque;

use temperline_model::{AudioPacket, EncodedSample, Rational};

pub use audio::AudioTrack;
pub use sink::{Sink, WriteError};
pub use video::VideoTrack;

use audio::AudioState;
use bytes::Bytes;
use video::VideoState;

const QUEUE_LIMIT: usize = 4 << 20;
const CHUNK_LIMIT: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Video,
    Audio,
}

pub struct MovieWriter<S: Sink> {
    sink: S,
    video: VideoState,
    audio: Option<AudioState>,
    audio_end: Option<Rational>,
    recorded: Option<i64>,
    queue: VecDeque<AudioPacket>,
    queued: usize,
    position: u64,
    mdat: u64,
    previous: Option<Kind>,
    chunk_bytes: usize,
    failed: bool,
}

impl<S: Sink> MovieWriter<S> {
    pub fn new(
        mut sink: S,
        video: VideoTrack,
        audio: Option<AudioTrack>,
        recorded: Option<i64>,
    ) -> Result<Self, WriteError> {
        let video = VideoState::new(video)?;
        let audio = audio.as_ref().map(AudioState::new).transpose()?;
        let mut header = Bytes::default();
        header.boxed(b"ftyp", |brands| {
            brands.put(b"isom").u32(0x200).put(b"isomiso2iso6mp41");
        });
        let mdat = header.0.len() as u64;
        header.u32(1).put(b"mdat").u64(16);
        sink.write_at(0, &header.0)?;
        let position = header.0.len() as u64;
        let queue = VecDeque::new();
        Ok(Self {
            sink,
            video,
            audio,
            audio_end: None,
            recorded,
            queue,
            queued: 0,
            position,
            mdat,
            previous: None,
            chunk_bytes: 0,
            failed: false,
        })
    }

    pub fn add_video(&mut self, sample: EncodedSample) -> Result<(), WriteError> {
        self.ready()?;
        let timing = self.video.timing(&sample)?;
        let size = u32::try_from(sample.data.len())
            .ok()
            .filter(|&size| size > 0);
        let size = size.ok_or(WriteError::Invalid("video sample size"))?;
        let lead = sample.decode - Rational::new(1, 2);
        if self.queue.front().is_some_and(|packet| packet.time <= lead) {
            self.drain_audio(Some(sample.decode))?;
        }
        let (offset, extends) = self.append(Kind::Video, &sample.data)?;
        self.video
            .record(timing, size, sample.keyframe, offset, extends);
        Ok(())
    }

    pub fn add_audio(&mut self, packet: AudioPacket) -> Result<(), WriteError> {
        self.ready()?;
        let audio = self
            .audio
            .as_ref()
            .ok_or(WriteError::Invalid("no audio track"))?;
        audio.check(&packet)?;
        self.queued += packet.data.len();
        self.queue.push_back(packet);
        if self.queued > QUEUE_LIMIT {
            self.drain_audio(None)?;
        }
        Ok(())
    }

    pub fn end_audio_at(&mut self, time: Rational) {
        self.audio_end = Some(time);
    }

    pub fn finish(mut self) -> Result<S, WriteError> {
        self.ready()?;
        self.drain_audio(None)?;
        self.video.close()?;
        if let Some(audio) = self.audio.as_mut() {
            audio.close();
        }
        let size = self.position - self.mdat;
        self.sink.write_at(self.mdat + 8, &size.to_be_bytes())?;
        let movie = moov::movie(
            &self.video,
            self.audio.as_ref(),
            self.audio_end,
            self.recorded,
        );
        self.sink.write_at(self.position, &movie)?;
        Ok(self.sink)
    }

    fn ready(&self) -> Result<(), WriteError> {
        if self.failed {
            return Err(WriteError::Invalid("an earlier write failed"));
        }
        Ok(())
    }

    fn drain_audio(&mut self, until: Option<Rational>) -> Result<(), WriteError> {
        while self
            .queue
            .front()
            .is_some_and(|packet| until.is_none_or(|until| packet.time <= until))
        {
            let Some(packet) = self.queue.pop_front() else {
                break;
            };
            self.queued -= packet.data.len();
            let (offset, extends) = self.append(Kind::Audio, &packet.data)?;
            if let Some(audio) = self.audio.as_mut() {
                audio.record(&packet, offset, extends);
            }
        }
        Ok(())
    }

    fn append(&mut self, kind: Kind, data: &[u8]) -> Result<(u64, bool), WriteError> {
        let offset = self.position;
        if let Err(error) = self.sink.write_at(offset, data) {
            self.failed = true;
            return Err(error.into());
        }
        self.position += data.len() as u64;
        let extends = self.previous.replace(kind) == Some(kind) && self.chunk_bytes < CHUNK_LIMIT;
        self.chunk_bytes = if extends {
            self.chunk_bytes.saturating_add(data.len())
        } else {
            data.len()
        };
        Ok((offset, extends))
    }
}
