// SPDX-License-Identifier: AGPL-3.0-only

use crate::vec2::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SceneKind {
    Daylight,
    Indoor,
    Night,
    Sunset,
    Candlelight,
    Stage,
    Neon,
    Fireworks,
    Snow,
    Fog,
    Water,
    Forest,
    Portrait,
    Monochrome,
    NightShot,
    #[default]
    Unsure,
}

impl SceneKind {
    pub const ALL: [Self; 16] = [
        Self::Daylight,
        Self::Indoor,
        Self::Night,
        Self::Sunset,
        Self::Candlelight,
        Self::Stage,
        Self::Neon,
        Self::Fireworks,
        Self::Snow,
        Self::Fog,
        Self::Water,
        Self::Forest,
        Self::Portrait,
        Self::Monochrome,
        Self::NightShot,
        Self::Unsure,
    ];

    pub fn from_labels<S: AsRef<str>>(labels: &[S]) -> Self {
        let words: Vec<String> = labels
            .iter()
            .map(|label| label.as_ref().to_lowercase())
            .collect();
        RULES
            .iter()
            .find(|(_, candidates)| {
                words
                    .iter()
                    .any(|word| candidates.iter().any(|candidate| word.contains(candidate)))
            })
            .map_or(Self::Unsure, |(kind, _)| *kind)
    }
}

const RULES: &[(SceneKind, &[&str])] = &[
    (
        SceneKind::NightShot,
        &["nightshot", "night shot", "infrared"],
    ),
    (
        SceneKind::Sunset,
        &["sunset", "sunrise", "dusk", "golden hour"],
    ),
    (SceneKind::Candlelight, &["candle"]),
    (SceneKind::Fireworks, &["firework"]),
    (SceneKind::Neon, &["neon"]),
    (SceneKind::Stage, &["stage", "concert"]),
    (SceneKind::Night, &["night", "dark"]),
    (SceneKind::Snow, &["snow"]),
    (SceneKind::Fog, &["fog", "mist"]),
    (SceneKind::Water, &["sea", "ocean", "beach", "water"]),
    (SceneKind::Forest, &["forest", "tree", "greenery"]),
    (
        SceneKind::Portrait,
        &["portrait", "face", "people", "person"],
    ),
    (
        SceneKind::Monochrome,
        &["monochrome", "black and white", "grayscale", "sepia"],
    ),
    (SceneKind::Indoor, &["indoor", "room", "house"]),
    (SceneKind::Daylight, &["daylight", "outdoor", "sky"]),
];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneHints {
    pub scene_kind: SceneKind,
    pub labels: Vec<String>,
    pub face_count: usize,
    pub has_people: bool,
    pub is_monochrome: bool,
    pub is_night_shot: bool,
    pub skin_tint: Option<Vec2>,
}

impl SceneHints {
    pub fn from_labels<S: AsRef<str>>(labels: &[S], face_count: usize) -> Self {
        Self {
            scene_kind: SceneKind::from_labels(labels),
            labels: labels
                .iter()
                .map(|label| label.as_ref().to_owned())
                .collect(),
            face_count,
            has_people: face_count > 0,
            ..Self::default()
        }
    }
}
