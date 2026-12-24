// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{ColourDecider, SceneKind, ShotStatistics, Vec2};

#[test]
fn dull_footage_gets_a_clear_colour_lift() {
    let cases = [
        (SceneKind::Portrait, 1),
        (SceneKind::Forest, 0),
        (SceneKind::Indoor, 0),
    ];
    for (scene_kind, face_count) in cases {
        let statistics = ShotStatistics {
            noise: 0.004,
            colourfulness: 0.07,
            mean_luma: 0.35,
            face_count,
            scene_kind,
            ..ShotStatistics::default()
        };
        let colour = ColourDecider::correction(&statistics).primary().colour;
        assert!(colour > 1.17 && colour <= 1.5, "{scene_kind:?}: {colour}");
    }
}

#[test]
fn noisy_footage_is_held_back() {
    let statistics = ShotStatistics {
        noise: 0.08,
        colourfulness: 0.07,
        mean_luma: 0.35,
        scene_kind: SceneKind::Indoor,
        ..ShotStatistics::default()
    };
    assert!(ColourDecider::correction(&statistics).primary().colour < 1.12);
}

#[test]
fn lift_stops_at_the_noise_limit_without_being_halved() {
    let statistics = ShotStatistics {
        colourfulness: 0.02,
        ..ShotStatistics::default()
    };
    let values = ColourDecider::correction(&statistics).primary();
    assert!(values.colour > 1.12, "{}", values.colour);
    assert!(ColourDecider::self_check_failures(&values, &statistics).is_empty());
}

#[test]
fn neutral_footage_is_warmed_and_warm_or_night_footage_is_not() {
    let neutral = ShotStatistics::default();
    let warmed = ColourDecider::correction(&neutral).primary().mid_tint;
    assert!(warmed.x > 0.01 && warmed.y < -0.01, "{warmed:?}");

    let already_warm = ShotStatistics {
        mid_tint: Vec2::new(-0.02, 0.02),
        ..ShotStatistics::default()
    };
    let night = ShotStatistics {
        scene_kind: SceneKind::Night,
        ..ShotStatistics::default()
    };
    for statistics in [already_warm, night] {
        let tint = ColourDecider::correction(&statistics).primary().mid_tint;
        assert!(tint.x <= 0.0001, "{tint:?}");
    }
}
