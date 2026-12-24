// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{
    ColourValues, EventClip, SameEventMatching, SceneKind, ShotCorrection, ShotReason,
};

const BASE_SECONDS: f64 = 1_000_000.0;

fn clip(black: f32, minutes: f64, scene_kind: SceneKind) -> EventClip {
    EventClip {
        correction: ShotCorrection::new(
            vec![ColourValues {
                black,
                ..ColourValues::default()
            }],
            1.0,
            ShotReason::default(),
        ),
        recorded_at_unix_seconds: BASE_SECONDS + minutes * 60.0,
        scene_kind,
    }
}

fn first_black(clip: &EventClip) -> f32 {
    clip.correction.primary().black
}

#[test]
fn nearby_same_kind_clips_pull_thirty_percent() {
    let clips = [
        clip(-10.0, 0.0, SceneKind::Daylight),
        clip(-2.0, 5.0, SceneKind::Daylight),
    ];
    let result = SameEventMatching::harmonize(&clips);
    assert!((first_black(&result[0]) - (-7.6)).abs() < 0.01);
    assert!((first_black(&result[1]) - (-4.4)).abs() < 0.01);
    assert!(
        result[0]
            .correction
            .reason
            .contains(ShotReason::SAME_EVENT_MATCHED)
    );
}

#[test]
fn distant_clips_stay_untouched() {
    let clips = [
        clip(-10.0, 0.0, SceneKind::Daylight),
        clip(-2.0, 11.0, SceneKind::Daylight),
    ];
    let result = SameEventMatching::harmonize(&clips);
    assert_eq!(first_black(&result[0]), -10.0);
    assert_eq!(first_black(&result[1]), -2.0);
    assert!(
        !result[0]
            .correction
            .reason
            .contains(ShotReason::SAME_EVENT_MATCHED)
    );
}

#[test]
fn different_scene_kinds_stay_untouched() {
    let clips = [
        clip(-10.0, 0.0, SceneKind::Daylight),
        clip(-2.0, 1.0, SceneKind::Night),
    ];
    let result = SameEventMatching::harmonize(&clips);
    assert_eq!(first_black(&result[0]), -10.0);
    assert_eq!(first_black(&result[1]), -2.0);
}

#[test]
fn cluster_average_uses_all_neighbours() {
    let clips = [
        clip(-9.0, 0.0, SceneKind::Indoor),
        clip(0.0, 2.0, SceneKind::Indoor),
        clip(-3.0, 4.0, SceneKind::Indoor),
    ];
    let result = SameEventMatching::harmonize(&clips);
    assert!((first_black(&result[0]) - (-6.75)).abs() < 0.01);
    assert!((first_black(&result[1]) - (-1.8)).abs() < 0.01);
}

#[test]
fn matching_clips_keep_their_tone_and_colour() {
    let same = EventClip {
        correction: ShotCorrection::new(
            vec![ColourValues {
                gamma: 0.9,
                contrast: 1.1,
                colour: 1.2,
                ..ColourValues::default()
            }],
            1.0,
            ShotReason::default(),
        ),
        recorded_at_unix_seconds: BASE_SECONDS,
        scene_kind: SceneKind::Daylight,
    };
    let result = SameEventMatching::harmonize(&[same.clone(), same.clone(), same]);
    let values = result[0].correction.primary();
    assert!((values.gamma - 0.9).abs() < 0.001);
    assert!((values.contrast - 1.1).abs() < 0.001);
    assert!((values.colour - 1.2).abs() < 0.001);
}
