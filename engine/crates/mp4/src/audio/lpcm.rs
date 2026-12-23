// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{AudioCodec, AudioInfo};

pub(crate) const HEADER_BYTES: usize = 7;

pub(crate) fn info(header: &[u8]) -> Option<AudioInfo> {
    let descriptor = *header.get(5)?;
    let bits_per_sample = [16, 20, 24, 0][usize::from(descriptor >> 6)];
    let sample_rate = [48_000, 96_000, 44_100, 32_000][usize::from(descriptor >> 4 & 3)];
    let channels = u16::from(descriptor & 7) + 1;
    (bits_per_sample != 0).then_some(AudioInfo {
        codec: AudioCodec::Lpcm,
        sample_rate,
        channels,
        bits_per_sample,
    })
}

fn group_samples(info: AudioInfo) -> usize {
    if info.channels == 1 { 2 } else { 4 }
}

pub(crate) fn block_bytes(info: AudioInfo) -> usize {
    let channels = usize::from(info.channels);
    if info.bits_per_sample == 16 {
        return channels * 2;
    }
    let group = group_samples(info);
    let mut samples = group;
    while !samples.is_multiple_of(channels) {
        samples += group;
    }
    samples * usize::from(info.bits_per_sample) / 8
}

pub(crate) fn frame_bytes(info: AudioInfo) -> usize {
    usize::from(info.channels) * if info.bits_per_sample == 16 { 2 } else { 3 }
}

pub(crate) fn unpack(data: &[u8], info: AudioInfo) -> Vec<u8> {
    if info.bits_per_sample == 16 {
        return data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[high, low]| [low, high])
            .collect();
    }
    let samples = group_samples(info);
    let group_bytes = samples * usize::from(info.bits_per_sample) / 8;
    let mut output = Vec::with_capacity(data.len() / group_bytes * samples * 3);
    for group in data.chunks_exact(group_bytes) {
        let (words, tail) = group.split_at(samples * 2);
        for (sample, &[high, middle]) in words.as_chunks::<2>().0.iter().enumerate() {
            let low = match info.bits_per_sample {
                24 => tail[sample],
                _ if sample % 2 == 0 => tail[sample / 2] & 0xF0,
                _ => tail[sample / 2] << 4,
            };
            output.extend_from_slice(&[low, middle, high]);
        }
    }
    output
}
