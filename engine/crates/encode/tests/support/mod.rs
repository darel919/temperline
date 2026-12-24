// SPDX-License-Identifier: AGPL-3.0-only

use std::fs;
use std::process::Command;

use temperline_model::{EncodedSample, OutputFrame, Raster, Rational, VideoCodec};

pub fn luma_code(x: usize, y: usize, index: usize, ten_bit: bool) -> u16 {
    let diagonal = (x + y / 2 + index * 4) % 256;
    let ramp = if diagonal < 128 {
        diagonal
    } else {
        255 - diagonal
    };
    let code = 40 + ramp as u16 + u16::from((x / 32 + y / 32).is_multiple_of(2)) * 30;
    if ten_bit { code * 4 } else { code }
}

pub fn frame(size: Raster, ten_bit: bool, index: usize, time: Rational) -> OutputFrame {
    let mut luma = Vec::new();
    let mut chroma = Vec::new();
    let push = |plane: &mut Vec<u8>, code: u16| {
        if ten_bit {
            plane.extend_from_slice(&(code << 6).to_le_bytes());
        } else {
            plane.push(code as u8);
        }
    };
    for y in 0..size.height {
        for x in 0..size.width {
            push(&mut luma, luma_code(x, y, index, ten_bit));
        }
    }
    let neutral = if ten_bit { 512 } else { 128 };
    for y in 0..size.height / 2 {
        for x in 0..size.width / 2 {
            let shift = ((x + y) % 64) as u16;
            push(&mut chroma, neutral + shift);
            push(&mut chroma, neutral - shift);
        }
    }
    OutputFrame {
        size,
        ten_bit,
        luma,
        chroma,
        time,
    }
}

fn parameter_sets(codec: VideoCodec, record: &[u8]) -> (usize, Vec<Vec<u8>>) {
    let mut sets = Vec::new();
    let take = |at: &mut usize, sets: &mut Vec<Vec<u8>>| {
        let length = usize::from(u16::from_be_bytes([record[*at], record[*at + 1]]));
        sets.push(record[*at + 2..*at + 2 + length].to_vec());
        *at += 2 + length;
    };
    if codec == VideoCodec::Hevc {
        let mut at = 23;
        for _ in 0..record[22] {
            let count = u16::from_be_bytes([record[at + 1], record[at + 2]]);
            at += 3;
            for _ in 0..count {
                take(&mut at, &mut sets);
            }
        }
        (usize::from(record[21] & 3) + 1, sets)
    } else {
        let mut at = 6;
        for _ in 0..record[5] & 31 {
            take(&mut at, &mut sets);
        }
        let count = record[at];
        at += 1;
        for _ in 0..count {
            take(&mut at, &mut sets);
        }
        (usize::from(record[4] & 3) + 1, sets)
    }
}

fn annex_b(codec: VideoCodec, record: &[u8], samples: &[EncodedSample]) -> Vec<u8> {
    let (prefix, sets) = parameter_sets(codec, record);
    let mut stream = Vec::new();
    let mut unit = |data: &[u8]| {
        stream.extend_from_slice(&[0, 0, 0, 1]);
        stream.extend_from_slice(data);
    };
    for sample in samples {
        if sample.keyframe {
            sets.iter().for_each(|set| unit(set));
        }
        let mut at = 0;
        while at < sample.data.len() {
            let length = sample.data[at..at + prefix]
                .iter()
                .fold(0, |total, byte| total << 8 | usize::from(*byte));
            at += prefix;
            unit(&sample.data[at..at + length]);
            at += length;
        }
    }
    stream
}

pub struct Decoded {
    pub pictures: Vec<u8>,
    pub tags: String,
}

pub fn decode(name: &str, codec: VideoCodec, record: &[u8], samples: &[EncodedSample]) -> Decoded {
    let extension = if codec == VideoCodec::Hevc {
        "hevc"
    } else {
        "h264"
    };
    let path = std::env::temp_dir().join(format!(
        "temperline-encode-{}-{name}.{extension}",
        std::process::id()
    ));
    fs::write(&path, annex_b(codec, record, samples)).expect("write stream");
    let decoded = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&path)
        .args(["-fps_mode", "passthrough", "-f", "rawvideo", "-"])
        .output()
        .expect("run ffmpeg");
    let probed = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries"])
        .arg("stream=color_range,color_space,color_transfer,color_primaries")
        .args(["-of", "default=noprint_wrappers=1"])
        .arg(&path)
        .output()
        .expect("run ffprobe");
    fs::remove_file(&path).expect("remove stream");
    assert!(
        decoded.status.success(),
        "{}",
        String::from_utf8_lossy(&decoded.stderr)
    );
    Decoded {
        pictures: decoded.stdout,
        tags: String::from_utf8_lossy(&probed.stdout).into_owned(),
    }
}

pub fn luma_psnr(pictures: &[u8], size: Raster, ten_bit: bool, count: usize) -> f64 {
    let bytes = if ten_bit { 2 } else { 1 };
    let luma = size.width * size.height * bytes;
    let picture = luma * 3 / 2;
    assert_eq!(pictures.len(), picture * count, "decoded picture count");
    let mut error = 0.0;
    for (index, decoded) in pictures.chunks_exact(picture).enumerate() {
        for (at, pixel) in decoded[..luma].chunks_exact(bytes).enumerate() {
            let value = pixel
                .iter()
                .rev()
                .fold(0u16, |total, byte| total << 8 | u16::from(*byte));
            let expected = luma_code(at % size.width, at / size.width, index, ten_bit);
            error += (f64::from(value) - f64::from(expected)).powi(2);
        }
    }
    let peak: f64 = if ten_bit { 1023.0 } else { 255.0 };
    10.0 * (peak * peak / (error / (size.width * size.height * count) as f64)).log10()
}
