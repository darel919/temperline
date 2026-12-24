// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{
    BrightnessPercentiles, ColourDecider, ColourValues, SceneKind, SelfCheckFailure,
    ShotCorrection, ShotReason, ShotStatistics, ToneStatistics, Vec2,
};

use super::support::Rng;

fn primary(statistics: &ShotStatistics) -> ColourValues {
    ColourDecider::correction(statistics).primary()
}

fn rotated(value: Vec2, degrees: f32) -> Vec2 {
    let radians = degrees * std::f32::consts::PI / 180.0;
    Vec2::new(
        radians.cos() * value.x - radians.sin() * value.y,
        radians.sin() * value.x + radians.cos() * value.y,
    )
}

fn random_tint(rng: &mut Rng) -> Vec2 {
    Vec2::new(rng.range(-0.3, 0.3), rng.range(-0.3, 0.3))
}

fn random_statistics(rng: &mut Rng) -> ShotStatistics {
    let mut samples: Vec<f32> = (0..5).map(|_| rng.range(0.0, 1.0)).collect();
    samples.sort_by(f32::total_cmp);
    let brightness = BrightnessPercentiles {
        p0_5: samples[0],
        p5: samples[1],
        p50: samples[2],
        p95: samples[3],
        p99_5: samples[4],
    };
    ShotStatistics {
        brightness,
        clipped_share: rng.range(0.0, 0.2),
        noise: rng.range(0.0, 0.3),
        colourfulness: rng.range(0.0, 1.0),
        mean_luma: rng.range(0.0, 1.0),
        shadow_tint: random_tint(rng),
        mid_tint: random_tint(rng),
        highlight_tint: random_tint(rng),
        quarter_tints: (0..4).map(|_| random_tint(rng)).collect(),
        skin_tint: rng.flag().then(|| random_tint(rng)),
        face_count: rng.index(4),
        scene_kind: SceneKind::ALL[rng.index(SceneKind::ALL.len())],
        is_monochrome: rng.flag(),
        is_night_shot: rng.flag(),
        ..ShotStatistics::default()
    }
}

#[test]
fn neutral_clip_gets_only_lift() {
    let values = primary(&ShotStatistics::default());
    assert_eq!(values.mid_tint, Vec2::new(0.02, -0.02));
    assert_eq!(values.shadow_tint, values.mid_tint * 0.5);
    assert_eq!(values.highlight_tint, values.mid_tint * 0.5);
    assert_eq!(values.black, 0.0);
    assert_eq!(values.white, 0.0);
    assert_eq!(values.gamma, 1.0);
    assert!(values.contrast > 1.0);
    assert!(values.colour > 1.0);
}

#[test]
fn monochrome_keeps_colour_at_one() {
    let values = primary(&ShotStatistics {
        is_monochrome: true,
        ..ShotStatistics::default()
    });
    assert_eq!(values.colour, 1.0);
    assert_eq!(values.mid_tint, Vec2::ZERO);
    assert_eq!(values.highlight_tint, Vec2::ZERO);
    assert!(values.contrast > 1.0);
}

#[test]
fn night_shot_corrects_contrast_only() {
    let values = primary(&ShotStatistics {
        is_night_shot: true,
        ..ShotStatistics::default()
    });
    assert_eq!(values.colour, 1.0);
    assert_eq!(values.mid_tint, Vec2::ZERO);
    assert_eq!(values.black, 0.0);
    assert_eq!(values.white, 0.0);
    assert_eq!(values.gamma, 1.0);
    assert!(values.contrast >= 1.03);
}

#[test]
fn night_stays_dark() {
    let brightness = BrightnessPercentiles {
        p0_5: 0.02,
        p5: 0.05,
        p50: 0.2,
        p95: 0.5,
        p99_5: 0.6,
    };
    let values = primary(&ShotStatistics {
        brightness,
        scene_kind: SceneKind::Night,
        ..ShotStatistics::default()
    });
    assert_eq!(values.white, 0.0);
    assert!(values.gamma > 0.95);
}

#[test]
fn sunset_keeps_its_warmth() {
    let warm = Vec2::new(-0.03, 0.03);
    let values = primary(&ShotStatistics {
        shadow_tint: warm,
        mid_tint: warm,
        highlight_tint: warm,
        scene_kind: SceneKind::Sunset,
        ..ShotStatistics::default()
    });
    assert_eq!(values.mid_tint, Vec2::ZERO);
    assert!(values.contrast < 1.06);
}

#[test]
fn conflicting_tints_give_no_cast_correction() {
    let correction = ColourDecider::correction(&ShotStatistics {
        shadow_tint: Vec2::new(0.04, 0.0),
        mid_tint: Vec2::ZERO,
        highlight_tint: Vec2::new(-0.04, 0.0),
        ..ShotStatistics::default()
    });
    assert_eq!(correction.confidence, 0.0);
    let neutral = primary(&ShotStatistics::default());
    assert_eq!(correction.primary().shadow_tint, neutral.shadow_tint);
    assert_eq!(correction.primary().mid_tint, neutral.mid_tint);
    assert_eq!(correction.primary().highlight_tint, neutral.highlight_tint);
}

#[test]
fn green_cast_is_removed_at_eighty_percent() {
    let tint = Vec2::new(-0.03, -0.03);
    let values = primary(&ShotStatistics {
        shadow_tint: tint,
        mid_tint: tint,
        highlight_tint: tint,
        ..ShotStatistics::default()
    });
    let removed = values.mid_tint - primary(&ShotStatistics::default()).mid_tint;
    assert!((removed.x - tint.x * 0.8).abs() < 0.002);
    assert!((removed.y - tint.y * 0.8).abs() < 0.002);
}

#[test]
fn warm_cast_is_removed_at_fifty_percent() {
    let tint = Vec2::new(-0.03, 0.03);
    let values = primary(&ShotStatistics {
        shadow_tint: tint,
        mid_tint: tint,
        highlight_tint: tint,
        ..ShotStatistics::default()
    });
    assert!((values.mid_tint.x - tint.x * 0.5).abs() < 0.002);
    assert!((values.mid_tint.y - tint.y * 0.5).abs() < 0.002);
}

#[test]
fn agreement_confidence_uses_three_and_eight_degrees() {
    let base = Vec2::new(0.05, 0.0);
    assert_eq!(
        ColourDecider::agreement_confidence(&[base, rotated(base, 2.0)]),
        1.0
    );
    assert!(ColourDecider::agreement_confidence(&[base, rotated(base, 3.0)]) > 0.99);
    assert_eq!(
        ColourDecider::agreement_confidence(&[base, rotated(base, 10.0)]),
        0.0
    );
    let half = ColourDecider::agreement_confidence(&[base, rotated(base, 5.5)]);
    assert!((half - 0.5).abs() < 0.02);
}

#[test]
fn confident_disagreement_zeroes_confidence() {
    let correction = ColourDecider::correction(&ShotStatistics {
        shadow_tint: Vec2::new(0.05, 0.0),
        mid_tint: Vec2::new(0.0, 0.05),
        highlight_tint: Vec2::new(-0.05, 0.0),
        ..ShotStatistics::default()
    });
    assert!(correction.confidence < 0.2);
}

#[test]
fn self_check_rejects_deliberately_bad_correction() {
    let bad = ColourValues {
        black: -40.0,
        white: 60.0,
        gamma: 0.5,
        contrast: 4.0,
        colour: 3.0,
        mid_tint: Vec2::new(0.2, -0.2),
        ..ColourValues::default()
    };
    let failures = ColourDecider::self_check_failures(&bad, &ShotStatistics::default());
    assert!(failures.contains(&SelfCheckFailure::Clipping));
    assert!(failures.contains(&SelfCheckFailure::Noise));
    assert!(failures.contains(&SelfCheckFailure::Colourfulness));
}

#[test]
fn self_check_passes_a_gentle_lift() {
    let values = ColourValues {
        contrast: 1.06,
        colour: 1.08,
        ..ColourValues::default()
    };
    let failures = ColourDecider::self_check_failures(&values, &ShotStatistics::default());
    assert!(failures.is_empty());
}

#[test]
fn self_check_halves_until_it_passes() {
    let statistics = ShotStatistics {
        colourfulness: 0.58,
        ..ShotStatistics::default()
    };
    let values = ColourDecider::self_checked(
        ColourValues {
            colour: 1.25,
            ..ColourValues::default()
        },
        &statistics,
    );
    assert!(values.colour < 1.25);
    assert!(ColourDecider::self_check_failures(&values, &statistics).is_empty());
}

#[test]
fn noisy_dark_footage_gets_less_colour() {
    let clean = primary(&ShotStatistics {
        noise: 0.01,
        colourfulness: 0.0,
        ..ShotStatistics::default()
    });
    let noisy = primary(&ShotStatistics {
        noise: 0.2,
        colourfulness: 0.0,
        ..ShotStatistics::default()
    });
    assert!(noisy.colour < clean.colour);
}

#[test]
fn colourful_footage_gets_less_colour() {
    let muted = primary(&ShotStatistics {
        colourfulness: 0.02,
        ..ShotStatistics::default()
    });
    let vivid = primary(&ShotStatistics {
        colourfulness: 0.5,
        ..ShotStatistics::default()
    });
    assert!(vivid.colour < muted.colour);
}

#[test]
fn murky_clip_is_opened_up() {
    let brightness = BrightnessPercentiles {
        p0_5: 0.2,
        p5: 0.3,
        p50: 0.25,
        p95: 0.6,
        p99_5: 0.7,
    };
    let values = primary(&ShotStatistics {
        brightness,
        ..ShotStatistics::default()
    });
    assert!(values.black < 0.0);
    assert!(values.white > 0.0);
    assert!(values.gamma < 1.0);
}

#[test]
fn unsure_scene_gets_half_the_fix() {
    let brightness = BrightnessPercentiles {
        p0_5: 0.2,
        p5: 0.3,
        p50: 0.25,
        p95: 0.6,
        p99_5: 0.7,
    };
    let certain = primary(&ShotStatistics {
        brightness,
        scene_kind: SceneKind::Indoor,
        ..ShotStatistics::default()
    });
    let unsure = primary(&ShotStatistics {
        brightness,
        scene_kind: SceneKind::Unsure,
        ..ShotStatistics::default()
    });
    assert!(unsure.black.abs() <= certain.black.abs());
    assert!(unsure.contrast > 1.0);
}

#[test]
fn quarter_tint_drift_produces_up_to_four_steps() {
    let quarters = [
        Vec2::new(0.03, 0.0),
        Vec2::new(-0.03, 0.0),
        Vec2::new(0.03, 0.0),
        Vec2::new(-0.03, 0.0),
    ];
    let correction = ColourDecider::correction(&ShotStatistics {
        quarter_tints: quarters.to_vec(),
        ..ShotStatistics::default()
    });
    assert_eq!(correction.steps().len(), 4);
    assert!(correction.reason.contains(ShotReason::DRIFT_BLENDED));
}

#[test]
fn steady_shot_has_one_step() {
    let steady = Vec2::new(0.01, 0.0);
    let correction = ColourDecider::correction(&ShotStatistics {
        quarter_tints: vec![steady; 4],
        ..ShotStatistics::default()
    });
    assert_eq!(correction.steps().len(), 1);
}

#[test]
fn a_shot_that_brightens_is_corrected_section_by_section() {
    let dim = ToneStatistics {
        brightness: BrightnessPercentiles {
            p0_5: 0.08,
            p5: 0.1,
            p50: 0.2,
            p95: 0.5,
            p99_5: 0.6,
        },
        mean_luma: 0.2,
        ..ToneStatistics::default()
    };
    let bright = ToneStatistics::default();
    let correction = ColourDecider::correction(&ShotStatistics {
        sections: vec![dim, dim, bright, bright],
        ..ShotStatistics::default()
    });
    let steps = correction.steps();
    assert_eq!(steps.len(), 4);
    let first = steps.first().map_or(1.0, |step| step.gamma);
    let last = steps.last().map_or(0.0, |step| step.gamma);
    assert!(first < last);
    let first_white = steps.first().map_or(0.0, |step| step.white);
    let last_white = steps.last().map_or(0.0, |step| step.white);
    assert!(first_white > last_white);
}

#[test]
fn corrections_stay_within_hard_limits_for_random_statistics() {
    let mut rng = Rng::new(7);
    for _ in 0..200 {
        let statistics = random_statistics(&mut rng);
        let correction = ColourDecider::correction(&statistics);
        assert!((1..=4).contains(&correction.steps().len()));
        assert!((0.0..=1.0).contains(&correction.confidence));
        for step in correction.steps() {
            assert!(ColourDecider::within_limits(step));
        }
    }
}

#[test]
fn shot_correction_keeps_at_least_one_step() {
    let correction = ShotCorrection::new(Vec::new(), 0.5, ShotReason::default());
    assert_eq!(correction.steps(), &[ColourValues::default()]);
}
