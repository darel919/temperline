// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::detect_field_order;
use temperline_analysis::field_order::adjacent_pairs;
use temperline_model::{Plane, Rational, ScanSource, ScanType, VideoFrame};

const WIDTH: usize = 64;
const HEIGHT: usize = 48;

type Pattern = fn(usize, usize, f64) -> u8;

fn to_byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn moving_pattern(x: usize, y: usize, time: f64) -> u8 {
    to_byte(128.0 + 100.0 * (x as f64 * 0.18 + y as f64 * 0.31 + time * 60.0).sin())
}

fn still_pattern(x: usize, y: usize, _time: f64) -> u8 {
    to_byte(128.0 + 100.0 * (x as f64 * 0.2 + y as f64 * 0.3).sin())
}

fn frame(luma: Plane, index: i64, top_field_first: bool) -> VideoFrame {
    let chroma = || Plane::filled(luma.width / 2, luma.height / 2, 128);
    VideoFrame {
        cb: chroma(),
        cr: chroma(),
        luma,
        presentation_time: Rational::new(index, 25),
        top_field_first,
        repeat_first_field: false,
        is_progressive: false,
        is_damaged: false,
    }
}

fn interlaced(
    index: usize,
    top_field_first: bool,
    progressive: bool,
    pattern: Pattern,
) -> VideoFrame {
    let time = index as f64 / 25.0;
    let half = 0.5 / 25.0;
    let mut samples = vec![0_u8; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        let is_top = y % 2 == 0;
        let sample_time = if progressive || top_field_first == is_top {
            time
        } else {
            time + half
        };
        for x in 0..WIDTH {
            samples[y * WIDTH + x] = pattern(x, y, sample_time);
        }
    }
    let luma = Plane {
        width: WIDTH,
        height: HEIGHT,
        samples,
    };
    frame(luma, index as i64, top_field_first)
}

fn sequence(
    count: usize,
    top_field_first: bool,
    progressive: bool,
    pattern: Pattern,
) -> Vec<VideoFrame> {
    (0..count)
        .map(|index| interlaced(index, top_field_first, progressive, pattern))
        .collect()
}

#[test]
fn detects_top_first() {
    let frames = sequence(10, true, false, moving_pattern);
    let result = detect_field_order(&frames, None);
    assert_eq!(result.scan, ScanType::TopFirst);
    assert_eq!(result.source, ScanSource::Content);
    assert!(result.confidence > 0.5);
}

#[test]
fn detects_bottom_first() {
    let frames = sequence(10, false, false, moving_pattern);
    let result = detect_field_order(&frames, None);
    assert_eq!(result.scan, ScanType::BottomFirst);
    assert_eq!(result.source, ScanSource::Content);
    assert!(result.confidence > 0.5);
}

#[test]
fn corrects_a_wrong_stream_flag() {
    let frames = sequence(10, false, false, moving_pattern);
    let result = detect_field_order(&frames, Some(true));
    assert_eq!(result.scan, ScanType::BottomFirst);
    assert_eq!(result.source, ScanSource::Content);
}

#[test]
fn keeps_a_correct_stream_flag() {
    let frames = sequence(10, true, false, moving_pattern);
    let result = detect_field_order(&frames, Some(true));
    assert_eq!(result.scan, ScanType::TopFirst);
    assert_eq!(result.source, ScanSource::Stream);
}

#[test]
fn detects_progressive_content() {
    let frames = sequence(10, true, true, moving_pattern);
    let result = detect_field_order(&frames, None);
    assert_eq!(result.scan, ScanType::Progressive);
    assert_eq!(result.source, ScanSource::Content);
}

#[test]
fn static_clip_keeps_the_flag() {
    let frames = sequence(8, true, false, still_pattern);
    let result = detect_field_order(&frames, Some(true));
    assert_eq!(result.scan, ScanType::TopFirst);
    assert_eq!(result.source, ScanSource::Stream);
}

#[test]
fn static_clip_without_flag_is_unsure() {
    let frames = sequence(8, true, false, still_pattern);
    let result = detect_field_order(&frames, None);
    assert_eq!(result.confidence, 0.0);
}

#[test]
fn non_adjacent_pairs_are_ignored() {
    let frames: Vec<VideoFrame> = [0_i64, 1, 2, 5, 6]
        .into_iter()
        .map(|index| frame(Plane::filled(8, 8, 0), index, true))
        .collect();
    assert_eq!(adjacent_pairs(&frames).len(), 3);
}

#[test]
fn empty_input_falls_back_to_the_flag() {
    let result = detect_field_order(&[], Some(false));
    assert_eq!(result.scan, ScanType::BottomFirst);
    assert_eq!(result.source, ScanSource::Stream);
}

#[test]
fn empty_input_without_flag_defaults_to_top_first() {
    let result = detect_field_order(&[], None);
    assert_eq!(result.scan, ScanType::TopFirst);
    assert_eq!(result.confidence, 0.0);
}
