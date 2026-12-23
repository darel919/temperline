// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{ColourDecider, SceneKind, ShotStatistics};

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
        assert!(colour > 1.17 && colour <= 1.25, "{scene_kind:?}: {colour}");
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
