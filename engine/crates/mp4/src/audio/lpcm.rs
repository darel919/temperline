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

#[cfg(test)]
mod tests {
    use temperline_model::{AudioCodec, AudioInfo};

    use super::unpack;

    fn pack(samples: &[u32], bits: u16) -> Vec<u8> {
        let mut packed: Vec<u8> = samples
            .iter()
            .flat_map(|sample| [(sample >> 16) as u8, (sample >> 8) as u8])
            .collect();
        if bits == 24 {
            packed.extend(samples.iter().map(|&sample| sample as u8));
        } else {
            packed.extend(
                samples
                    .chunks(2)
                    .map(|pair| (pair[0] as u8 & 0xF0) | (pair[1] as u8 >> 4 & 0x0F)),
            );
        }
        packed
    }

    #[test]
    fn large_sample_groups_keep_every_bit() {
        for channels in [1u16, 2, 4, 6, 8] {
            for bits in [20u16, 24] {
                let mask = if bits == 24 { 0x00FF_FFFF } else { 0x00FF_FFF0 };
                let group: u32 = if channels == 1 { 2 } else { 4 };
                let samples: Vec<u32> = (0..group * u32::from(channels))
                    .map(|index| (0x0012_3456 + index * 0x000A_1B30) & mask)
                    .collect();
                let data: Vec<u8> = samples
                    .chunks(group as usize)
                    .flat_map(|chunk| pack(chunk, bits))
                    .collect();
                let info = AudioInfo {
                    codec: AudioCodec::Lpcm,
                    sample_rate: 48_000,
                    channels,
                    bits_per_sample: bits,
                };
                let expected: Vec<u8> = samples
                    .iter()
                    .flat_map(|&sample| [sample as u8, (sample >> 8) as u8, (sample >> 16) as u8])
                    .collect();
                assert_eq!(unpack(&data, info), expected, "{channels} x {bits}");
            }
        }
    }
}
