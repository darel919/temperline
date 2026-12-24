// SPDX-License-Identifier: AGPL-3.0-only

mod support;

use support::clips::{self, PAL, Scratch};
use support::fields::{self, Random};

fn damage(original: &[u8], round: u64, random: &mut Random) -> Vec<u8> {
    let mut data = original.to_vec();
    for _ in 0..1 + random.below(1 + round * 2) {
        let at = random.below(data.len() as u64) as usize;
        match random.below(5) {
            0 => data[at] = random.below(256) as u8,
            1 => {
                let end = (at + random.below(4096) as usize).min(data.len());
                data[at..end].fill(if round.is_multiple_of(2) { 0 } else { 0xFF });
            }
            2 => {
                let end = (at + random.below(4096) as usize).min(data.len());
                data.drain(at..end);
                data.push(0);
            }
            _ => data[at] ^= 1 << random.below(8),
        }
    }
    if round.is_multiple_of(3) {
        data.truncate(random.below(data.len() as u64) as usize);
    }
    data
}

fn damage_headers(original: &[u8], random: &mut Random) -> Vec<u8> {
    let mut data = original.to_vec();
    let starts: Vec<usize> = (0..data.len().saturating_sub(12))
        .filter(|&at| {
            data[at..at + 3] == [0, 0, 1] && matches!(data[at + 3], 0x00 | 0xB3 | 0xB5 | 0xB8)
        })
        .collect();
    for _ in 0..1 + random.below(4) {
        let start = starts[random.below(starts.len() as u64) as usize];
        let at = start + 4 + random.below(8) as usize;
        data[at] ^= 1 << random.below(8);
    }
    data
}

fn survive(original: &[u8], rounds: u64, seed: u64) {
    let mut random = Random(seed);
    for round in 0..rounds {
        let data = if round % 2 == 0 {
            damage(original, round, &mut random)
        } else {
            damage_headers(original, &mut random)
        };
        clips::serial(data.clone());
        clips::parallel(data, 1 + (round % 4) as usize);
    }
}

#[test]
fn damaged_field_streams_never_crash() {
    survive(
        &fields::program_stream(&fields::elementary_stream(3, 9)),
        200,
        0x9E37_79B9,
    );
}

#[test]
fn damaged_encoded_streams_never_crash() {
    if !clips::ffmpeg_available() {
        return;
    }
    let scratch = Scratch::new();
    let encoder = [
        "-c:v",
        "mpeg2video",
        "-b:v",
        "3M",
        "-bf",
        "2",
        "-flags",
        "+ilme+ildct",
        "-f",
        "dvd",
    ];
    let path = clips::encode(&scratch, &PAL, 1, false, &encoder);
    survive(&std::fs::read(path).unwrap(), 200, 0xDEAD_BEEF);
}

#[test]
fn random_bytes_never_crash() {
    let mut random = Random(77);
    for round in 0..200 {
        let mut data: Vec<u8> = (0..random.below(20_000))
            .map(|_| random.below(256) as u8)
            .collect();
        for at in (0..data.len().saturating_sub(4)).step_by(64 + round % 100) {
            data[at..at + 4].copy_from_slice(&[
                0,
                0,
                1,
                if round % 2 == 0 {
                    0xE0
                } else {
                    random.below(256) as u8
                },
            ]);
        }
        clips::serial(data.clone());
        clips::parallel(data, 2);
    }
}

#[test]
fn a_late_sequence_extension_cannot_change_the_frame_size() {
    let mut stream = fields::elementary_stream(3, 9);
    stream.extend_from_slice(&[0, 0, 1, 0xB7]);
    stream.extend_from_slice(&[0, 0, 1, 0xB5, 0x14, 0x83, 0xE0, 0x01, 0x00, 0x00]);
    let (frames, _) = clips::serial(fields::program_stream(&stream));
    let size = frames.first().map(|frame| frame.luma.width);
    assert!(frames.iter().all(|frame| Some(frame.luma.width) == size));
    assert!(frames.iter().all(|frame| frame.luma.width <= 720));
}
