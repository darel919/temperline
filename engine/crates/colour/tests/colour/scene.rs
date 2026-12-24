// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{SceneHints, SceneKind};

#[test]
fn labels_map_to_scene_kinds() {
    assert_eq!(
        SceneKind::from_labels(&["sunset over the sea"]),
        SceneKind::Sunset
    );
    assert_eq!(SceneKind::from_labels(&["night"]), SceneKind::Night);
    assert_eq!(SceneKind::from_labels(&["snow field"]), SceneKind::Snow);
    assert_eq!(SceneKind::from_labels(&["forest"]), SceneKind::Forest);
    assert_eq!(SceneKind::from_labels(&["neon sign"]), SceneKind::Neon);
    assert_eq!(SceneKind::from_labels(&["candle"]), SceneKind::Candlelight);
    assert_eq!(SceneKind::from_labels(&["portrait"]), SceneKind::Portrait);
    assert_eq!(
        SceneKind::from_labels(&["black and white"]),
        SceneKind::Monochrome
    );
    assert_eq!(SceneKind::from_labels(&["nightshot"]), SceneKind::NightShot);
}

#[test]
fn unknown_labels_are_unsure() {
    let none: [&str; 0] = [];
    assert_eq!(SceneKind::from_labels(&none), SceneKind::Unsure);
    assert_eq!(
        SceneKind::from_labels(&["something else"]),
        SceneKind::Unsure
    );
}

#[test]
fn hints_from_labels_carry_faces() {
    let hints = SceneHints::from_labels(&["portrait"], 2);
    assert_eq!(hints.scene_kind, SceneKind::Portrait);
    assert_eq!(hints.face_count, 2);
    assert!(hints.has_people);
}
