// SPDX-License-Identifier: AGPL-3.0-only

pub mod support;

use support::footage::{PAL, plane, video_frame};
use support::render::{Picture, configuration, mean, pictures, run};
use temperline_gpu::{EngineConfiguration, EngineError};
use temperline_model::{ScanType, VideoFrame};

const WIDTH: usize = 720;
const HEIGHT: usize = 576;

fn frame(cb: impl Fn(usize, usize) -> i32, cr: impl Fn(usize, usize) -> i32) -> VideoFrame {
    let chroma = |sample: &dyn Fn(usize, usize) -> i32| {
        plane(WIDTH / 2, HEIGHT / 2, |x, y| sample(x, y) as u8)
    };
    video_frame(
        plane(WIDTH, HEIGHT, |_, _| 120),
        chroma(&cb),
        chroma(&cr),
        0,
    )
}

fn sequence(
    cb: impl Fn(usize, usize, usize) -> i32,
    cr: impl Fn(usize, usize, usize) -> i32,
) -> Vec<VideoFrame> {
    (0..12)
        .map(|index| {
            let mut result = frame(|x, y| cb(x, y, index), |x, y| cr(x, y, index));
            result.luma = plane(WIDTH, HEIGHT, |x, y| 100 + ((x / 8 + y / 8) % 2) as u8 * 40);
            result.presentation_time = temperline_model::Rational::new(index as i64, 25);
            result
        })
        .collect()
}

fn full_quality(frames: &[VideoFrame], remaster: bool) -> Result<Vec<Picture>, EngineError> {
    let base = configuration(PAL, PAL, ScanType::TopFirst);
    Ok(pictures(&run(
        frames,
        EngineConfiguration { remaster, ..base },
    )?))
}

fn draft(frame: VideoFrame, scan: ScanType, remaster: bool) -> Result<Picture, EngineError> {
    let base = configuration(PAL, PAL, scan);
    let rendered = run(
        &[frame],
        EngineConfiguration {
            draft: true,
            remaster,
            ..base
        },
    )?;
    rendered
        .first()
        .map(support::render::picture)
        .ok_or(EngineError::RenderFailed)
}

fn drifting(x: usize, y: usize, index: usize) -> i32 {
    (((x / 24) * 5 + (y / 24) * 3 + index * 7) % 5) as i32 * 3 - 6
}

fn speckle(x: usize, y: usize) -> i32 {
    ((x * 7 + y * 13) % 5) as i32 * 5 - 10
}

fn spread(samples: &[u8]) -> f64 {
    let centre = mean(samples);
    let squares: f64 = samples
        .iter()
        .map(|&sample| (f64::from(sample) - centre).powi(2))
        .sum();
    (squares / samples.len() as f64).sqrt()
}

fn flat_positions(samples: &[u8]) -> Vec<usize> {
    let columns = WIDTH / 2;
    (2 * columns + 2..samples.len() - 2 * columns - 2)
        .filter(|&index| {
            (0..5).all(|row| {
                (0..5).all(|column| {
                    let other = index + row * columns + column - 2 * columns - 2;
                    samples[other].abs_diff(samples[index]) <= 2
                })
            })
        })
        .collect()
}

#[test]
fn colour_speckle_is_calmed_while_brightness_is_untouched() -> Result<(), EngineError> {
    for scan in [ScanType::Progressive, ScanType::TopFirst] {
        let noisy = || frame(|x, y| 128 + speckle(x, y), |x, y| 128 + speckle(y, x));
        let plain = draft(noisy(), scan, false)?;
        let cleaned = draft(noisy(), scan, true)?;
        assert!(spread(&cleaned.cb) < spread(&plain.cb) * 0.5);
        assert!(spread(&cleaned.cr) < spread(&plain.cr) * 0.5);
        assert!(cleaned.luma == plain.luma);
    }
    Ok(())
}

#[test]
fn a_strong_colour_edge_stays_sharp() -> Result<(), EngineError> {
    let edge = || frame(|x, _| if x < 180 { 90 } else { 170 }, |_, _| 128);
    let plain = draft(edge(), ScanType::Progressive, false)?;
    let cleaned = draft(edge(), ScanType::Progressive, true)?;
    assert!(cleaned.cb == plain.cb && cleaned.cr == plain.cr && cleaned.luma == plain.luma);
    Ok(())
}

#[test]
fn the_two_fields_never_share_colour() -> Result<(), EngineError> {
    let fields = || frame(|_, y| if y % 2 == 0 { 134 } else { 122 }, |_, _| 128);
    let plain = draft(fields(), ScanType::TopFirst, false)?;
    let cleaned = draft(fields(), ScanType::TopFirst, true)?;
    assert!(cleaned.cb == plain.cb && cleaned.cr == plain.cr && cleaned.luma == plain.luma);
    Ok(())
}

#[test]
fn colour_that_flickers_from_frame_to_frame_is_steadied() -> Result<(), EngineError> {
    let frames = sequence(
        |x, y, i| 128 + drifting(x, y, i),
        |x, y, i| 128 + drifting(y, x, i),
    );
    let plain = full_quality(&frames, false)?;
    let cleaned = full_quality(&frames, true)?;
    assert!(spread(&cleaned[12].cb) < spread(&plain[12].cb) * 0.7);
    assert!(spread(&cleaned[12].cr) < spread(&plain[12].cr) * 0.7);
    Ok(())
}

#[test]
fn a_moving_colour_leaves_no_trail() -> Result<(), EngineError> {
    let patch = |x: usize, y: usize, i: usize| {
        if (i * 12..i * 12 + 40).contains(&x) && (100..180).contains(&y) {
            190
        } else {
            128
        }
    };
    let frames = sequence(patch, |_, _, _| 128);
    let plain = full_quality(&frames, false)?;
    let cleaned = full_quality(&frames, true)?;
    for (before, after) in plain.iter().zip(&cleaned) {
        let flat = flat_positions(&before.cb);
        assert!(flat.len() > before.cb.len() * 9 / 10);
        assert!(
            flat.iter()
                .all(|&at| before.cb[at].abs_diff(after.cb[at]) <= 3)
        );
    }
    Ok(())
}
