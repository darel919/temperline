// SPDX-License-Identifier: AGPL-3.0-only

mod support;

use std::ffi::OsStr;
use std::path::Path;

use temperline_model::VideoFrame;

use support::clips::{self, Format, PAL, Scratch};
use support::fields;

const NTSC: Format = Format {
    size: "720x480",
    rate: "60000/1001",
};
const DVD: [&str; 8] = ["-c:v", "mpeg2video", "-b:v", "6M", "-bf", "2", "-f", "dvd"];
const INTERLACED: [&str; 2] = ["-flags", "+ilme+ildct"];

fn reference(scratch: &Scratch, path: &Path) -> Vec<u8> {
    let raw = scratch.0.join("reference.yuv");
    let options = [
        "-map",
        "0:v",
        "-pix_fmt",
        "yuv420p",
        "-fps_mode",
        "passthrough",
        "-f",
        "rawvideo",
    ];
    let mut arguments = vec![OsStr::new("-i"), path.as_os_str()];
    arguments.extend(options.map(OsStr::new));
    arguments.push(raw.as_os_str());
    clips::ffmpeg(&arguments);
    std::fs::read(raw).unwrap_or_default()
}

fn planes(frames: &[VideoFrame]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for frame in frames {
        for plane in [&frame.luma, &frame.cb, &frame.cr] {
            bytes.extend_from_slice(&plane.samples);
        }
    }
    bytes
}

struct Difference {
    largest: u8,
    psnr: f64,
}

fn compare(actual: &[u8], expected: &[u8]) -> Difference {
    assert_eq!(actual.len(), expected.len(), "decoded size differs");
    let largest = actual
        .iter()
        .zip(expected)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    let squared: u64 = actual
        .iter()
        .zip(expected)
        .map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2))
        .sum();
    let error = squared as f64 / actual.len().max(1) as f64;
    Difference {
        largest,
        psnr: if error == 0.0 {
            99.0
        } else {
            10.0 * (255.0 * 255.0 / error).log10()
        },
    }
}

fn check(scratch: &Scratch, name: &str, path: &Path, elementary: Option<&Path>) {
    let data = std::fs::read(path).unwrap_or_default();
    let (frames, error) = clips::serial(data.clone());
    assert_eq!(error, None, "{name}");
    assert!(
        frames.iter().all(|frame| !frame.is_damaged),
        "{name}: damaged frames"
    );
    let decoded = planes(&frames);
    let against_ffmpeg = compare(&decoded, &reference(scratch, elementary.unwrap_or(path)));
    println!(
        "{name}: {} frames, ffmpeg PSNR {:.2} max {}",
        frames.len(),
        against_ffmpeg.psnr,
        against_ffmpeg.largest
    );
    assert!(against_ffmpeg.psnr >= 50.0, "{name}");
    let (threaded, error) = clips::parallel(data, 4);
    assert_eq!(error, None, "{name}");
    assert!(threaded == frames, "{name}: parallel output differs");
}

fn check_encoded(name: &str, format: &Format, noise: bool, extra: &[&str]) {
    if !clips::ffmpeg_available() {
        return;
    }
    let scratch = Scratch::new();
    let encoder: Vec<&str> = extra.iter().chain(&DVD).copied().collect();
    let path = clips::encode(&scratch, format, 4, noise, &encoder);
    check(&scratch, name, &path, None);
}

#[test]
fn interlaced_pal() {
    check_encoded("pal", &PAL, false, &INTERLACED);
}

#[test]
fn interlaced_ntsc() {
    check_encoded("ntsc", &NTSC, false, &INTERLACED);
}

#[test]
fn alternate_scan_and_tables() {
    let extra = [
        "-flags",
        "+ilme+ildct",
        "-intra_vlc",
        "1",
        "-alternate_scan",
        "1",
        "-non_linear_quant",
        "1",
        "-qmax",
        "28",
        "-dc",
        "10",
    ];
    check_encoded("alternate", &PAL, true, &extra);
}

#[test]
fn noisy_high_quality_closed_groups() {
    check_encoded(
        "closed",
        &PAL,
        true,
        &[
            "-flags",
            "+ilme+ildct+cgop",
            "-sc_threshold",
            "1000000000",
            "-qmin",
            "1",
            "-g",
            "12",
        ],
    );
}

#[test]
fn progressive_coded() {
    check_encoded("progressive", &PAL, false, &[]);
}

#[test]
fn intra_pictures_stay_within_one_level() {
    if !clips::ffmpeg_available() {
        return;
    }
    let scratch = Scratch::new();
    let encoder = [
        "-c:v",
        "mpeg2video",
        "-g",
        "1",
        "-b:v",
        "8M",
        "-flags",
        "+ildct",
        "-f",
        "dvd",
    ];
    let path = clips::encode(&scratch, &PAL, 2, true, &encoder);
    check(&scratch, "intra", &path, None);
}

#[test]
fn field_pictures() {
    if !clips::ffmpeg_available() {
        return;
    }
    let scratch = Scratch::new();
    let elementary = fields::elementary_stream(3, 41);
    let (stream, raw) = (scratch.0.join("fields.mpg"), scratch.0.join("fields.m2v"));
    std::fs::write(&stream, fields::program_stream(&elementary)).unwrap();
    std::fs::write(&raw, &elementary).unwrap();
    check(&scratch, "field pictures", &stream, Some(&raw));
}

#[test]
fn dropping_a_parallel_reader_early_does_not_hang() {
    use temperline_model::FrameSource;
    use temperline_mpeg::video::ParallelVideoReader;

    let data = fields::program_stream(&fields::elementary_stream(12, 5));
    for taken in [0, 1, 7] {
        let source = std::sync::Arc::new(data.clone());
        let mut reader = ParallelVideoReader::starting_at(source, 0, None, 3).unwrap();
        for _ in 0..taken {
            assert!(reader.next_frame().unwrap().is_some());
        }
    }
}

#[test]
fn conformance_samples_match_the_reference_decoder() {
    let Some(samples) = std::env::var_os("TEMPERLINE_SAMPLES") else {
        eprintln!("SKIPPED conformance samples: TEMPERLINE_SAMPLES is not set");
        return;
    };
    for name in ["field.mpg", "ct3.mpg"] {
        let path = Path::new(&samples).join(name);
        let scratch = Scratch::new();
        let raw = scratch.0.join("reference.yuv");
        let mut arguments = ["-flags", "unaligned", "-idct", "auto", "-i"]
            .map(OsStr::new)
            .to_vec();
        arguments.push(path.as_os_str());
        let options = [
            "-pix_fmt",
            "yuv420p",
            "-fps_mode",
            "passthrough",
            "-f",
            "rawvideo",
        ];
        arguments.extend(options.map(OsStr::new));
        arguments.push(raw.as_os_str());
        clips::ffmpeg(&arguments);
        let expected = std::fs::read(raw).unwrap();
        let (frames, _) = clips::serial(std::fs::read(path).unwrap());
        let first = &frames.first().expect("no frames").luma;
        let size = first.width * first.height * 3 / 2;
        let count = expected.len() / size;
        let intact: Vec<_> = frames
            .iter()
            .zip(expected.chunks_exact(size))
            .filter(|(frame, _)| !frame.is_damaged)
            .collect();
        let worst = intact
            .iter()
            .map(|(frame, reference)| {
                compare(&planes(std::slice::from_ref(*frame)), reference).psnr
            })
            .fold(99.0, f64::min);
        println!(
            "{name}: decoded {} of {count}, worst PSNR {worst:.2}",
            frames.len()
        );
        assert!(frames.len() + 2 >= count, "{name}");
        assert!(intact.len() + 1 >= count, "{name}");
        assert!(worst >= 40.0, "{name}");
    }
}
