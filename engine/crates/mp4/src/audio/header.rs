// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{AudioCodec, AudioInfo};

pub(crate) struct FrameHeader {
    pub bytes: usize,
    pub samples: u32,
    pub info: AudioInfo,
}

pub(crate) struct Ac3Header {
    pub sample_rate_code: u8,
    pub frame_size_code: u8,
    pub stream_id: u8,
    pub stream_mode: u8,
    pub channel_mode: u8,
    pub low_frequency: u8,
}

impl Ac3Header {
    pub(crate) fn parse(data: &[u8]) -> Option<Self> {
        let &[
            0x0B,
            0x77,
            _,
            _,
            rate_and_size,
            identity,
            mode_high,
            mode_low,
            ..,
        ] = data
        else {
            return None;
        };
        let (sample_rate_code, frame_size_code) = (rate_and_size >> 6, rate_and_size & 0x3F);
        if identity >> 3 > 10 || sample_rate_code >= 3 || frame_size_code >= 38 {
            return None;
        }
        let channel_mode = mode_high >> 5;
        let mut bit = 3;
        if channel_mode & 1 != 0 && channel_mode != 1 {
            bit += 2;
        }
        if channel_mode & 4 != 0 {
            bit += 2;
        }
        if channel_mode == 2 {
            bit += 2;
        }
        let low_frequency = (u16::from_be_bytes([mode_high, mode_low]) >> (15 - bit)) as u8 & 1;
        Some(Self {
            sample_rate_code,
            frame_size_code,
            stream_id: identity >> 3,
            stream_mode: identity & 7,
            channel_mode,
            low_frequency,
        })
    }

    pub(crate) fn channels(&self) -> u16 {
        channel_count(self.channel_mode, self.low_frequency)
    }

    fn frame(&self) -> FrameHeader {
        const BITRATES: [usize; 19] = [
            32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
        ];
        let bitrate = BITRATES[usize::from(self.frame_size_code / 2)];
        let words = match self.sample_rate_code {
            0 => bitrate * 2,
            1 => bitrate * 320 / 147 + usize::from(self.frame_size_code & 1),
            _ => bitrate * 3,
        };
        let sample_rate = [48_000, 44_100, 32_000][usize::from(self.sample_rate_code)];
        let info = AudioInfo {
            codec: AudioCodec::Ac3,
            sample_rate,
            channels: self.channels(),
            bits_per_sample: 16,
        };
        FrameHeader {
            bytes: words * 2,
            samples: 1536,
            info,
        }
    }
}

pub(crate) fn channel_count(channel_mode: u8, low_frequency: u8) -> u16 {
    [2, 1, 2, 3, 3, 4, 4, 5][usize::from(channel_mode & 7)] + u16::from(low_frequency & 1)
}

fn layer2(data: &[u8]) -> Option<FrameHeader> {
    const BITRATES: [usize; 14] = [
        32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ];
    let &[0xFF, version, rates, mode, ..] = data else {
        return None;
    };
    let (bitrate_index, rate_index) = (usize::from(rates >> 4), usize::from(rates >> 2 & 3));
    if version & 0xFE != 0xFC || !(1..=14).contains(&bitrate_index) || rate_index >= 3 {
        return None;
    }
    let sample_rate: u32 = [44_100, 48_000, 32_000][rate_index];
    let padding = usize::from(rates >> 1 & 1);
    let channels = if mode >> 6 == 3 { 1 } else { 2 };
    let info = AudioInfo {
        codec: AudioCodec::MpegLayer2,
        sample_rate,
        channels,
        bits_per_sample: 16,
    };
    let bytes = 144_000 * BITRATES[bitrate_index - 1] / sample_rate as usize + padding;
    Some(FrameHeader {
        bytes,
        samples: 1152,
        info,
    })
}

pub(crate) fn parse(data: &[u8], codec: AudioCodec) -> Option<FrameHeader> {
    match codec {
        AudioCodec::Ac3 => Ac3Header::parse(data).map(|header| header.frame()),
        _ => layer2(data),
    }
}
