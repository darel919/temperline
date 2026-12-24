// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{AudioCodec, AudioInfo, AudioPacket, Rational};

use super::WriteError;
use super::entries;
use super::table::{SampleTable, Sizes};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrack {
    pub info: AudioInfo,
    pub first_packet: Vec<u8>,
}

pub(crate) struct AudioState {
    pub info: AudioInfo,
    pub entry: Vec<u8>,
    pub table: SampleTable,
    pub start: Rational,
    position: i64,
    pending: u32,
}

fn samples_at(time: Rational, rate: u32) -> i64 {
    let scaled = i128::from(time.numerator()) * i128::from(rate);
    let denominator = i128::from(time.denominator());
    i64::try_from((scaled * 2 + denominator).div_euclid(denominator * 2)).unwrap_or(i64::MAX)
}

impl AudioState {
    pub(crate) fn new(track: &AudioTrack) -> Result<Self, WriteError> {
        let info = track.info;
        if info.sample_rate == 0 || !(1..=8).contains(&info.channels) {
            return Err(WriteError::Invalid("audio track"));
        }
        let entry = entries::audio(track).ok_or(WriteError::Invalid("first audio packet"))?;
        let sizes = match info.codec {
            AudioCodec::Lpcm => Sizes::Uniform {
                size: pcm_frame_bytes(info),
                count: 0,
            },
            _ => Sizes::Each(Vec::new()),
        };
        Ok(Self {
            info,
            entry,
            table: SampleTable::new(sizes),
            start: Rational::ZERO,
            position: 0,
            pending: 0,
        })
    }

    pub(crate) fn check(&self, packet: &AudioPacket) -> Result<(), WriteError> {
        let whole = match self.info.codec {
            AudioCodec::Lpcm => packet
                .data
                .len()
                .is_multiple_of(pcm_frame_bytes(self.info) as usize),
            _ => true,
        };
        if packet.info != self.info
            || packet.data.is_empty()
            || !whole
            || packet.duration <= Rational::ZERO
        {
            return Err(WriteError::Invalid("audio packet"));
        }
        Ok(())
    }

    pub(crate) fn record(&mut self, packet: &AudioPacket, offset: u64, extends_chunk: bool) {
        let rate = self.info.sample_rate;
        if self.table.sizes.count() == 0 {
            self.start = packet.time;
        }
        let target = samples_at(packet.time - self.start, rate);
        self.close_pending(target.saturating_sub(self.position));
        let length = u32::try_from(samples_at(packet.duration, rate))
            .unwrap_or(u32::MAX)
            .max(1);
        let added = match &mut self.table.sizes {
            Sizes::Uniform { size, count } => {
                let frames = u32::try_from(packet.data.len() / *size as usize).unwrap_or(u32::MAX);
                *count = count.saturating_add(frames);
                self.table.durations.push(frames - 1, 1);
                self.pending = 1;
                self.position = self.position.saturating_add(i64::from(frames - 1));
                frames
            }
            Sizes::Each(sizes) => {
                sizes.push(u32::try_from(packet.data.len()).unwrap_or(u32::MAX));
                self.pending = length;
                1
            }
        };
        self.table.place(offset, added, extends_chunk);
    }

    fn close_pending(&mut self, until_next: i64) {
        if self.pending == 0 {
            return;
        }
        let delta = u32::try_from(until_next)
            .ok()
            .filter(|&delta| delta > 0)
            .unwrap_or(self.pending);
        self.table.durations.push(1, delta);
        self.position = self.position.saturating_add(i64::from(delta));
    }

    pub(crate) fn close(&mut self) {
        self.close_pending(i64::from(self.pending));
        self.pending = 0;
    }
}

pub(crate) fn pcm_frame_bytes(info: AudioInfo) -> u32 {
    u32::from(info.channels) * if info.bits_per_sample == 16 { 2 } else { 3 }
}
