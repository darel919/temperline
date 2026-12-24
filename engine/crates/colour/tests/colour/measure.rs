// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{SceneHints, SceneKind, ShotMeasurer, Vec2};
use temperline_model::VideoFrame;

use super::support::{bordered, frame, gradient, plane, uniform};

fn measure(frames: &[VideoFrame]) -> temperline_colour::ShotStatistics {
    ShotMeasurer::measure(frames, &SceneHints::default())
}

#[test]
fn flat_frame_has_matching_percentiles() {
    let statistics = measure(&[uniform(128, 0)]);
    let expected = 128.0 / 255.0;
    assert!((statistics.brightness.p50 - expected).abs() < 0.01);
    assert!((statistics.brightness.p5 - expected).abs() < 0.01);
    assert!((statistics.brightness.p95 - expected).abs() < 0.01);
    assert!((statistics.mean_luma - expected).abs() < 0.01);
}

#[test]
fn percentiles_are_ordered() {
    let statistics = measure(&[gradient(128, 128, 0), gradient(128, 128, 1)]);
    let brightness = statistics.brightness;
    assert!(brightness.p0_5 <= brightness.p5);
    assert!(brightness.p5 <= brightness.p50);
    assert!(brightness.p50 <= brightness.p95);
    assert!(brightness.p95 <= brightness.p99_5);
}

#[test]
fn monochrome_frames_are_recognised() {
    let statistics = measure(&[gradient(128, 128, 0)]);
    assert!(statistics.is_monochrome);
    assert!(statistics.colourfulness < 0.02);
}

#[test]
fn colour_frames_are_not_monochrome() {
    let statistics = measure(&[gradient(100, 150, 0)]);
    assert!(!statistics.is_monochrome);
    assert!(statistics.colourfulness > 0.02);
}

#[test]
fn green_cast_in_near_grey_is_measured() {
    let frames: Vec<_> = (0..4).map(|time| gradient(122, 120, time)).collect();
    let statistics = measure(&frames);
    assert!(statistics.mid_tint.x < -0.01);
    assert!(statistics.mid_tint.y < -0.02);
}

#[test]
fn black_borders_are_ignored() {
    let statistics = measure(&[bordered(128, 8)]);
    assert!(statistics.brightness.p5 > 0.4);
    assert!(statistics.brightness.p50 > 0.4);
}

#[test]
fn quarter_tints_find_drift_across_the_shot() {
    let frames = [
        gradient(122, 120, 0),
        gradient(122, 120, 1),
        gradient(134, 136, 2),
        gradient(134, 136, 3),
    ];
    let statistics = measure(&frames);
    assert_eq!(statistics.quarter_tints.len(), 4);
    assert!(statistics.quarter_tints[0].y < 0.0);
    assert!(statistics.quarter_tints[3].y > 0.0);
}

#[test]
fn a_ten_second_shot_is_measured_in_sections() {
    let frames: Vec<_> = (0..5).map(|index| gradient(128, 128, index * 2)).collect();
    assert_eq!(measure(&frames).sections.len(), 4);
}

#[test]
fn scene_hints_flow_into_statistics() {
    let skin = Vec2::new(-0.05, 0.08);
    let scene = SceneHints {
        scene_kind: SceneKind::Portrait,
        labels: vec!["portrait".to_owned()],
        face_count: 2,
        has_people: true,
        skin_tint: Some(skin),
        ..SceneHints::default()
    };
    let statistics = ShotMeasurer::measure(&[gradient(128, 128, 0)], &scene);
    assert_eq!(statistics.scene_kind, SceneKind::Portrait);
    assert_eq!(statistics.face_count, 2);
    assert!(statistics.has_people);
    assert_eq!(statistics.skin_tint, Some(skin));
    assert_eq!(statistics.scene_labels, vec!["portrait".to_owned()]);
}

#[test]
fn frame_count_and_duration_are_reported() {
    let frames: Vec<_> = (0..5).map(|time| uniform(100, time)).collect();
    let statistics = measure(&frames);
    assert_eq!(statistics.frame_count, 5);
    assert!((statistics.duration - 4.0 / 25.0).abs() < 0.001);
}

#[test]
fn empty_frames_give_empty_statistics() {
    let statistics = measure(&[]);
    assert_eq!(statistics.frame_count, 0);
    assert_eq!(statistics.brightness.p50, 0.0);
    assert_eq!(statistics.mid_tint, Vec2::ZERO);
}

#[test]
fn a_three_level_cast_measures_as_three_levels() {
    let luma = plane(64, 48, |x, _| 100 + (x % 32) as u8);
    let statistics = measure(&[frame(luma, 131, 126, 0)]);
    assert!((statistics.mid_tint.x - 3.0 / 255.0).abs() < 0.0001);
    assert!((statistics.mid_tint.y + 2.0 / 255.0).abs() < 0.0001);
}

#[test]
fn shadow_and_highlight_bands_split_the_displayed_range_in_thirds() {
    let tint_of = |luma| {
        let statistics = measure(&[frame(plane(64, 48, |_, _| luma), 131, 126, 0)]);
        [
            statistics.shadow_tint,
            statistics.mid_tint,
            statistics.highlight_tint,
        ]
        .map(|tint| tint != Vec2::ZERO)
    };
    assert_eq!(tint_of(16), [true, false, false]);
    assert_eq!(tint_of(88), [true, false, false]);
    assert_eq!(tint_of(89), [false, true, false]);
    assert_eq!(tint_of(162), [false, true, false]);
    assert_eq!(tint_of(163), [false, false, true]);
}
