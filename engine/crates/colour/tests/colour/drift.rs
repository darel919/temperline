// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{
    ColourDecider, ColourValues, SceneKind, ShotCorrection, ShotReason, ShotStatistics, Vec2,
};

fn steps_of(values: &[f32]) -> ShotCorrection {
    let steps = values
        .iter()
        .map(|&black| ColourValues {
            black,
            ..ColourValues::default()
        })
        .collect();
    ShotCorrection::new(steps, 1.0, ShotReason::default())
}

fn black_at(correction: &ShotCorrection, time: f64, duration: f64) -> f32 {
    correction.values_at(time, duration).black
}

#[test]
fn single_step_is_constant() {
    let correction = steps_of(&[-4.0]);
    assert_eq!(correction.values_at(0.0, 10.0).black, -4.0);
    assert_eq!(correction.values_at(9.0, 10.0).black, -4.0);
}

#[test]
fn two_steps_blend_over_two_seconds() {
    let correction = steps_of(&[-4.0, -8.0]);
    assert_eq!(black_at(&correction, 4.0, 10.0), -4.0);
    assert!((black_at(&correction, 5.0, 10.0) - (-6.0)).abs() < 0.01);
    assert_eq!(black_at(&correction, 6.0, 10.0), -8.0);
    assert_eq!(black_at(&correction, 9.0, 10.0), -8.0);
}

#[test]
fn each_section_gets_its_own_value_in_its_own_time() {
    let values = [-2.0, -4.0, -6.0, -8.0];
    let correction = steps_of(&values);
    for (index, expected) in values.iter().enumerate() {
        let time = index as f64 * 10.0 + 5.0;
        assert_eq!(black_at(&correction, time, 40.0), *expected);
    }
}

#[test]
fn blend_never_runs_past_a_step() {
    let correction = steps_of(&[0.0, -4.0, -8.0]);
    assert_eq!(black_at(&correction, 0.0, 10.0), 0.0);
    assert_eq!(black_at(&correction, 10.0, 10.0), -8.0);
    let mut previous = 0.0_f32;
    let mut time = 0.0_f64;
    while time <= 10.0 {
        let value = black_at(&correction, time, 10.0);
        assert!(value <= previous + 0.001);
        previous = value;
        time += 0.25;
    }
}

#[test]
fn short_shot_blends_over_its_whole_length() {
    let correction = steps_of(&[0.0, -10.0]);
    let middle = black_at(&correction, 0.5, 1.0);
    assert!(middle < 0.0);
    assert!(middle > -10.0);
}

#[test]
fn drift_never_reintroduces_a_tint_a_protected_scene_removed() {
    let quarters = [
        Vec2::new(0.04, 0.0),
        Vec2::new(-0.04, 0.0),
        Vec2::new(0.0, 0.04),
        Vec2::new(0.0, -0.04),
    ];
    let correction = ColourDecider::correction(&ShotStatistics {
        quarter_tints: quarters.to_vec(),
        scene_kind: SceneKind::Forest,
        ..ShotStatistics::default()
    });
    assert!(
        correction
            .steps()
            .iter()
            .all(|step| step.mid_tint == Vec2::ZERO && step.highlight_tint == Vec2::ZERO)
    );
}

#[test]
fn drift_is_not_corrected_without_confidence_in_the_cast() {
    let quarters = [
        Vec2::new(0.04, 0.0),
        Vec2::new(-0.04, 0.0),
        Vec2::new(0.0, 0.04),
        Vec2::new(0.0, -0.04),
    ];
    let correction = ColourDecider::correction(&ShotStatistics {
        shadow_tint: Vec2::new(0.04, 0.0),
        mid_tint: Vec2::new(0.0, 0.04),
        highlight_tint: Vec2::new(-0.04, 0.0),
        quarter_tints: quarters.to_vec(),
        ..ShotStatistics::default()
    });
    assert!(
        correction
            .steps()
            .iter()
            .all(|step| step.mid_tint == Vec2::ZERO)
    );
}
