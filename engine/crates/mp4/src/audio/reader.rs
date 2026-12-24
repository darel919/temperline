// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::sync::Arc;

use temperline_model::{AudioCodec, AudioInfo, AudioPacket, ByteSource, MediaError, Rational};
use temperline_mpeg::demux::{PesPacket, ProgramStream, TICKS_PER_SECOND};

use super::{header, lpcm};
use crate::probe;

pub struct AudioReader {
    demuxer: ProgramStream,
    origin: i64,
    stream: Option<(u8, u8)>,
    buffer: Vec<u8>,
    marks: VecDeque<(u64, i64)>,
    consumed: u64,
    next_time: Option<Rational>,
    ready: VecDeque<AudioPacket>,
}

impl AudioReader {
    pub fn new(source: Arc<dyn ByteSource>) -> Result<Self, MediaError> {
        let origin = probe::origin(&source)?;
        Ok(Self::with_origin(source, origin))
    }

    pub fn seeking(source: Arc<dyn ByteSource>, position: u64) -> Result<Self, MediaError> {
        let origin = probe::origin(&source)?;
        let mut reader = Self::with_origin(source.clone(), origin);
        reader.demuxer = ProgramStream::new(source, position);
        Ok(reader)
    }

    pub(crate) fn with_origin(source: Arc<dyn ByteSource>, origin: i64) -> Self {
        Self {
            demuxer: ProgramStream::new(source, 0),
            origin,
            stream: None,
            buffer: Vec::new(),
            marks: VecDeque::new(),
            consumed: 0,
            next_time: None,
            ready: VecDeque::new(),
        }
    }

    pub fn next_packet(&mut self) -> Result<Option<AudioPacket>, MediaError> {
        while self.ready.is_empty() {
            let Some(packet) = self.demuxer.next_packet()? else {
                return Ok(None);
            };
            self.accept(&packet);
        }
        Ok(self.ready.pop_front())
    }

    fn accept(&mut self, packet: &PesPacket) {
        let Some(codec) = self.codec(packet) else {
            return;
        };
        let body = match codec {
            AudioCodec::Lpcm => return self.accept_pcm(&packet.payload, packet.pts),
            AudioCodec::Ac3 => packet.payload.get(4..).unwrap_or_default(),
            AudioCodec::MpegLayer2 => &packet.payload,
        };
        if let Some(pts) = packet.pts {
            self.marks
                .push_back((self.consumed + self.buffer.len() as u64, pts));
        }
        self.buffer.extend_from_slice(body);
        self.split(codec);
    }

    fn codec(&mut self, packet: &PesPacket) -> Option<AudioCodec> {
        let (substream, codec) = match (packet.stream_id, packet.payload.first()) {
            (0xC0..=0xDF, _) => (0, AudioCodec::MpegLayer2),
            (0xBD, Some(&id @ 0x80..=0x87)) => (id, AudioCodec::Ac3),
            (0xBD, Some(&id @ 0xA0..=0xA7)) => (id, AudioCodec::Lpcm),
            _ => return None,
        };
        let chosen = *self.stream.get_or_insert((packet.stream_id, substream));
        (chosen == (packet.stream_id, substream)).then_some(codec)
    }

    fn split(&mut self, codec: AudioCodec) {
        let mut start = 0;
        while start < self.buffer.len() {
            let Some(header) = header::parse(&self.buffer[start..], codec) else {
                if self.buffer.len() - start < 8 {
                    break;
                }
                start += 1;
                continue;
            };
            let Some(frame) = self.buffer.get(start..start + header.bytes) else {
                break;
            };
            let data = frame.to_vec();
            let stamp = self.take_mark(self.consumed + start as u64);
            self.emit(data, stamp, header.samples, header.info);
            start += header.bytes;
        }
        self.buffer.drain(..start);
        self.consumed += start as u64;
        while self
            .marks
            .get(1)
            .is_some_and(|mark| mark.0 <= self.consumed)
        {
            self.marks.pop_front();
        }
    }

    fn take_mark(&mut self, offset: u64) -> Option<i64> {
        let mut found = None;
        while self.marks.front().is_some_and(|mark| mark.0 <= offset) {
            found = self.marks.pop_front().map(|mark| mark.1);
        }
        found
    }

    fn emit(&mut self, data: Vec<u8>, pts: Option<i64>, samples: u32, info: AudioInfo) {
        let mut time = self.next_time;
        if let Some(pts) = pts {
            let stamped = Rational::new(pts.saturating_sub(self.origin), TICKS_PER_SECOND);
            if time.is_none_or(|time| drifted(time, stamped)) {
                time = Some(stamped);
            }
        }
        let Some(time) = time else {
            return;
        };
        let duration = Rational::new(i64::from(samples), i64::from(info.sample_rate));
        self.next_time = Some(time + duration);
        self.ready.push_back(AudioPacket {
            data,
            time,
            duration,
            info,
        });
    }

    fn accept_pcm(&mut self, payload: &[u8], pts: Option<i64>) {
        let Some((head, body)) = payload.split_at_checked(lpcm::HEADER_BYTES) else {
            return;
        };
        let Some(info) = lpcm::info(head).filter(|_| !body.is_empty()) else {
            return;
        };
        self.buffer.extend_from_slice(body);
        let block = lpcm::block_bytes(info);
        let usable = self.buffer.len() / block * block;
        if usable == 0 {
            return;
        }
        let data = lpcm::unpack(&self.buffer[..usable], info);
        self.buffer.drain(..usable);
        let samples = u32::try_from(data.len() / lpcm::frame_bytes(info)).unwrap_or(u32::MAX);
        self.emit(data, pts, samples, info);
    }
}

fn drifted(time: Rational, stamped: Rational) -> bool {
    let limit = Rational::new(5, 1000);
    let difference = time - stamped;
    difference > limit || difference < Rational::ZERO - limit
}
