// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{AudioCodec, AudioInfo, VideoCodec};

use super::audio::AudioTrack;
use super::bytes::Bytes;
use super::video::VideoTrack;
use crate::audio::header::Ac3Header;

const MATRIX_BT601: u16 = 6;
const TRANSFER_BT709: u16 = 1;

pub(crate) fn primaries(pal: bool) -> u16 {
    if pal { 5 } else { 6 }
}

pub(crate) fn colour(pal: bool) -> [u16; 3] {
    [primaries(pal), TRANSFER_BT709, MATRIX_BT601]
}

pub(crate) fn video(track: &VideoTrack) -> Vec<u8> {
    let (entry, configuration) = match track.codec {
        VideoCodec::Hevc => (b"hvc1", b"hvcC"),
        VideoCodec::H264 => (b"avc1", b"avcC"),
    };
    let side = |length: usize| u16::try_from(length).unwrap_or(u16::MAX);
    let mut output = Bytes::default();
    output.boxed(entry, |body| {
        body.zeros(6)
            .u16(1)
            .zeros(16)
            .u16(side(track.size.width))
            .u16(side(track.size.height));
        body.u32(0x0048_0000)
            .u32(0x0048_0000)
            .u32(0)
            .u16(1)
            .zeros(32)
            .u16(0x18)
            .u16(0xFFFF);
        body.boxed(configuration, |payload| {
            payload.put(&track.configuration);
        });
        body.boxed(b"colr", |colr| {
            colr.put(b"nclx");
            colour(track.pal).iter().for_each(|&value| {
                colr.u16(value);
            });
            colr.u8(0);
        });
    });
    output.0
}

pub(crate) fn audio(track: &AudioTrack) -> Option<Vec<u8>> {
    let info = track.info;
    let mut output = Bytes::default();
    match info.codec {
        AudioCodec::Ac3 => {
            let header = Ac3Header::parse(&track.first_packet)?;
            sample_entry(&mut output, b"ac-3", info, |body| dac3(body, &header));
        }
        AudioCodec::MpegLayer2 => sample_entry(&mut output, b".mp2", info, |_| {}),
        AudioCodec::Lpcm => sample_entry(&mut output, b"ipcm", info, |body| {
            let width = if info.bits_per_sample == 16 { 16 } else { 24 };
            body.full(b"pcmC", 0, 0, |pcm| {
                pcm.u8(1).u8(width);
            });
            if info.channels > 1 {
                channel_layout(body, info.channels);
            }
        }),
    }
    Some(output.0)
}

fn channel_layout(body: &mut Bytes, channels: u16) {
    const CHANNELS_IN_ORDER: u8 = 0x11;
    const STEREO: u8 = 2;
    const EXPLICIT_POSITION: u8 = 126;
    let count = u8::try_from(channels).unwrap_or(u8::MAX);
    body.full(b"chnl", 1, 0, |layout| {
        layout.u8(CHANNELS_IN_ORDER).u8(count);
        match count {
            2 => {
                layout.u8(STEREO).u8(0);
            }
            6 => {
                layout.u8(0).u8(count).put(&[0, 1, 2, 3, 4, 5]);
            }
            _ => {
                layout.u8(0).u8(count);
                (0..count).for_each(|_| {
                    layout.u8(EXPLICIT_POSITION).zeros(3);
                });
            }
        }
    });
}

fn sample_entry(
    output: &mut Bytes,
    kind: &[u8; 4],
    info: AudioInfo,
    child: impl FnOnce(&mut Bytes),
) {
    let rate = u16::try_from(info.sample_rate);
    let version = u16::from(rate.is_err());
    let bits = if info.codec == AudioCodec::Lpcm && info.bits_per_sample != 16 {
        24
    } else {
        16
    };
    output.boxed(kind, |body| {
        body.zeros(6)
            .u16(1)
            .u16(version)
            .zeros(6)
            .u16(info.channels)
            .u16(bits)
            .u32(0)
            .u32(u32::from(rate.unwrap_or(1)) << 16);
        if version == 1 {
            body.full(b"srat", 0, 0, |exact| {
                exact.u32(info.sample_rate);
            });
        }
        child(body);
    });
}

fn dac3(body: &mut Bytes, header: &Ac3Header) {
    let packed = u32::from(header.sample_rate_code) << 22
        | u32::from(header.stream_id) << 17
        | u32::from(header.stream_mode) << 14
        | u32::from(header.channel_mode) << 11
        | u32::from(header.low_frequency) << 10
        | u32::from(header.frame_size_code >> 1) << 5;
    body.boxed(b"dac3", |payload| {
        payload.put(&packed.to_be_bytes()[1..]);
    });
}
