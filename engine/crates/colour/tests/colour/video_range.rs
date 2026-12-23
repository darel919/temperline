// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{
    BrightnessPercentiles, ColourDecider, ColourValues, ShotStatistics, ToneMath,
};

fn shown(code: f32, values: &ColourValues) -> f32 {
    ToneMath::tone(
        (code - 16.0) / 219.0,
        values.black,
        values.white,
        values.gamma,
        values.contrast,
    )
}

#[test]
fn a_night_shot_keeps_its_shadows() {
    let brightness = BrightnessPercentiles {
        p0_5: 26.0 / 255.0,
        p5: 26.0 / 255.0,
        p50: 28.0 / 255.0,
        p95: 51.0 / 255.0,
        p99_5: 160.0 / 255.0,
    };
    let statistics = ShotStatistics {
        brightness,
        colourfulness: 0.015,
        mean_luma: 0.13,
        scene_kind: temperline_colour::SceneKind::Night,
        ..ShotStatistics::default()
    };
    let values = ColourDecider::correction(&statistics).primary();

    assert!(shown(26.0, &values) >= (26.0 - 16.0) / 219.0 * 0.9);
    assert!(shown(28.0, &values) >= (28.0 - 16.0) / 219.0 * 0.9);
}

#[test]
fn footage_already_filling_video_range_is_not_stretched() {
    let brightness = BrightnessPercentiles {
        p0_5: 16.0 / 255.0,
        p5: 24.0 / 255.0,
        p50: 115.0 / 255.0,
        p95: 225.0 / 255.0,
        p99_5: 235.0 / 255.0,
    };
    let values = ColourDecider::correction(&ShotStatistics {
        brightness,
        ..ShotStatistics::default()
    })
    .primary();

    assert_eq!(values.black, 0.0);
    assert_eq!(values.white, 0.0);
}
