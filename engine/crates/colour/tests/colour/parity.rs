// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{
    BrightnessPercentiles, ChangeKind, ColourDecider, ColourTable, ColourValues, EventClip,
    ManualAdjustment, SameEventMatching, SceneCutDetector, SceneHints, SceneKind, ShotCorrection,
    ShotMeasurer, ShotReason, ShotStatistics, ToneStatistics, Vec2,
};

use super::json::{Json, parse};
use super::support::{gradient, uniform};

const FIXTURE: &str = include_str!("fixtures/swift_parity.json");
const TOLERANCE: f64 = 1e-4;

fn num(value: f32) -> Json {
    Json::Num(f64::from(value))
}

fn count(value: usize) -> Json {
    Json::Num(value as f64)
}

fn pair(value: Vec2) -> Json {
    Json::Arr(vec![num(value.x), num(value.y)])
}

fn field(name: &str, value: Json) -> (String, Json) {
    (name.to_owned(), value)
}

fn colour_values(values: &ColourValues) -> Json {
    Json::Obj(colour_fields(values))
}

fn colour_fields(values: &ColourValues) -> Vec<(String, Json)> {
    vec![
        field("black", num(values.black)),
        field("white", num(values.white)),
        field("gamma", num(values.gamma)),
        field("contrast", num(values.contrast)),
        field("colour", num(values.colour)),
        field("shadow", pair(values.shadow_tint)),
        field("mid", pair(values.mid_tint)),
        field("highlight", pair(values.highlight_tint)),
    ]
}

fn decision(name: &str, statistics: &ShotStatistics) -> Json {
    let correction = ColourDecider::correction(statistics);
    Json::Obj(vec![
        field("name", Json::Str(name.to_owned())),
        field("confidence", num(correction.confidence)),
        field("reason", count(correction.reason.bits() as usize)),
        field(
            "steps",
            Json::Arr(correction.steps().iter().map(colour_values).collect()),
        ),
    ])
}

fn measurement(name: &str, frames: &[temperline_model::VideoFrame]) -> Json {
    let statistics = ShotMeasurer::measure(frames, &SceneHints::default());
    let brightness = statistics.brightness;
    Json::Obj(vec![
        field("name", Json::Str(name.to_owned())),
        field(
            "brightness",
            Json::Arr(
                [
                    brightness.p0_5,
                    brightness.p5,
                    brightness.p50,
                    brightness.p95,
                    brightness.p99_5,
                ]
                .into_iter()
                .map(num)
                .collect(),
            ),
        ),
        field("clippedShare", num(statistics.clipped_share)),
        field("noise", num(statistics.noise)),
        field("colourfulness", num(statistics.colourfulness)),
        field("meanLuma", num(statistics.mean_luma)),
        field("shadow", pair(statistics.shadow_tint)),
        field("mid", pair(statistics.mid_tint)),
        field("highlight", pair(statistics.highlight_tint)),
        field(
            "quarters",
            Json::Arr(statistics.quarter_tints.iter().copied().map(pair).collect()),
        ),
        field("sections", count(statistics.sections.len())),
        field("isMonochrome", Json::Bool(statistics.is_monochrome)),
        field("frameCount", count(statistics.frame_count)),
        field("duration", Json::Num(statistics.duration)),
    ])
}

fn table_samples(table: &ColourTable) -> Json {
    let mut samples = Vec::new();
    for cr in (0..=32).step_by(8) {
        for cb in (0..=32).step_by(8) {
            for y in (0..=32).step_by(8) {
                let output = table.entry(y, cb, cr).unwrap_or_default();
                samples.push(Json::Arr(vec![
                    count(y),
                    count(cb),
                    count(cr),
                    num(output[0]),
                    num(output[1]),
                    num(output[2]),
                ]));
            }
        }
    }
    Json::Arr(samples)
}

fn change_name(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Blacks => "blacks",
        ChangeKind::Highlights => "highlights",
        ChangeKind::Shadows => "shadows",
        ChangeKind::Contrast => "contrast",
        ChangeKind::Colour => "colour",
        ChangeKind::Warmth => "warmth",
        ChangeKind::GreenTint => "greenTint",
        ChangeKind::MagentaTint => "magentaTint",
    }
}

fn dull_portrait() -> ShotStatistics {
    ShotStatistics {
        brightness: BrightnessPercentiles {
            p0_5: 0.2,
            p5: 0.3,
            p50: 0.25,
            p95: 0.6,
            p99_5: 0.7,
        },
        clipped_share: 0.03,
        noise: 0.004,
        colourfulness: 0.07,
        mean_luma: 0.35,
        shadow_tint: Vec2::new(-0.03, -0.03),
        mid_tint: Vec2::new(-0.03, -0.03),
        highlight_tint: Vec2::new(-0.02, -0.01),
        skin_tint: Some(Vec2::new(-0.05, 0.08)),
        face_count: 1,
        has_people: true,
        scene_kind: SceneKind::Portrait,
        ..ShotStatistics::default()
    }
}

fn decisions() -> Json {
    let warm = Vec2::new(-0.03, 0.03);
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
    let cases = [
        ("neutral", ShotStatistics::default()),
        ("dullPortrait", dull_portrait()),
        (
            "drifting",
            ShotStatistics {
                shadow_tint: Vec2::new(0.01, 0.0),
                mid_tint: Vec2::new(0.01, 0.0),
                highlight_tint: Vec2::new(0.01, 0.0),
                quarter_tints: vec![
                    Vec2::new(0.03, 0.0),
                    Vec2::new(-0.03, 0.0),
                    Vec2::new(0.03, 0.0),
                    Vec2::new(-0.03, 0.0),
                ],
                ..ShotStatistics::default()
            },
        ),
        (
            "nightShot",
            ShotStatistics {
                is_night_shot: true,
                ..ShotStatistics::default()
            },
        ),
        (
            "sunset",
            ShotStatistics {
                shadow_tint: warm,
                mid_tint: warm,
                highlight_tint: warm,
                scene_kind: SceneKind::Sunset,
                ..ShotStatistics::default()
            },
        ),
        (
            "brightening",
            ShotStatistics {
                sections: vec![
                    dim,
                    dim,
                    ToneStatistics::default(),
                    ToneStatistics::default(),
                ],
                ..ShotStatistics::default()
            },
        ),
    ];
    Json::Arr(
        cases
            .iter()
            .map(|(name, statistics)| decision(name, statistics))
            .collect(),
    )
}

fn measurements() -> Json {
    let grey: Vec<_> = (0..4).map(|time| gradient(122, 120, time)).collect();
    let flat: Vec<_> = (0..5).map(|time| uniform(100, time)).collect();
    Json::Arr(vec![
        measurement("greyCast", &grey),
        measurement("uniform", &flat),
    ])
}

fn tables() -> Json {
    let cast = ColourValues {
        mid_tint: Vec2::new(-0.03, -0.03),
        ..ColourValues::default()
    };
    let manual = ManualAdjustment {
        amount: 0.8,
        brightness: 0.2,
        contrast: -0.1,
        warmth: 0.5,
        colour: 0.3,
        ..ManualAdjustment::new(true)
    };
    let portrait = ColourDecider::correction(&dull_portrait()).primary();
    Json::Arr(vec![
        Json::Obj(vec![
            field("name", Json::Str("castMid".to_owned())),
            field(
                "samples",
                table_samples(&ColourTable::bake(cast, &ManualAdjustment::new(true))),
            ),
        ]),
        Json::Obj(vec![
            field("name", Json::Str("dullPortraitManual".to_owned())),
            field(
                "samples",
                table_samples(&ColourTable::bake(portrait, &manual)),
            ),
        ]),
    ])
}

fn changes() -> Json {
    let changes = ColourDecider::correction(&dull_portrait())
        .primary()
        .changes(100.0);
    Json::Arr(
        changes
            .iter()
            .map(|change| {
                Json::Obj(vec![
                    field("kind", Json::Str(change_name(change.kind).to_owned())),
                    field("percent", Json::Num(change.percent)),
                ])
            })
            .collect(),
    )
}

fn harmonized() -> Json {
    let blacks = [-9.0, 0.0, -3.0];
    let minutes = [0.0, 2.0, 4.0];
    let clips: Vec<EventClip> = blacks
        .iter()
        .zip(minutes)
        .map(|(&black, minute)| EventClip {
            correction: ShotCorrection::new(
                vec![ColourValues {
                    black,
                    ..ColourValues::default()
                }],
                1.0,
                ShotReason::default(),
            ),
            recorded_at_unix_seconds: 1_000_000.0 + minute * 60.0,
            scene_kind: SceneKind::Indoor,
        })
        .collect();
    Json::Arr(
        SameEventMatching::harmonize(&clips)
            .iter()
            .map(|clip| {
                let mut fields = colour_fields(&clip.correction.primary());
                fields.push(field(
                    "reason",
                    count(clip.correction.reason.bits() as usize),
                ));
                Json::Obj(fields)
            })
            .collect(),
    )
}

fn shots() -> Json {
    let frames: Vec<_> = (0..10)
        .map(|time| uniform(if time < 5 { 16 } else { 235 }, time))
        .collect();
    Json::Arr(
        SceneCutDetector::shots(&frames, SceneCutDetector::DEFAULT_THRESHOLD)
            .iter()
            .map(|range| Json::Arr(vec![count(range.start), count(range.end)]))
            .collect(),
    )
}

fn produced() -> Json {
    Json::Obj(vec![
        field("decisions", decisions()),
        field("measurements", measurements()),
        field("tables", tables()),
        field("changes", changes()),
        field("harmonized", harmonized()),
        field("shots", shots()),
    ])
}

fn compare(path: &str, expected: &Json, actual: &Json) -> Result<(), String> {
    match (expected, actual) {
        (Json::Num(expected), Json::Num(actual)) if (expected - actual).abs() <= TOLERANCE => {
            Ok(())
        }
        (Json::Bool(expected), Json::Bool(actual)) if expected == actual => Ok(()),
        (Json::Str(expected), Json::Str(actual)) if expected == actual => Ok(()),
        (Json::Arr(expected), Json::Arr(actual)) if expected.len() == actual.len() => expected
            .iter()
            .zip(actual)
            .enumerate()
            .try_for_each(|(index, (e, a))| compare(&format!("{path}[{index}]"), e, a)),
        (Json::Obj(expected), Json::Obj(actual)) if expected.len() == actual.len() => {
            expected.iter().try_for_each(|(key, e)| {
                let a = actual
                    .iter()
                    .find(|(name, _)| name == key)
                    .map(|(_, value)| value)
                    .ok_or_else(|| format!("{path}.{key}: missing in Rust output"))?;
                compare(&format!("{path}.{key}"), e, a)
            })
        }
        _ => Err(format!("{path}: swift {expected:?} != rust {actual:?}")),
    }
}

#[test]
fn rust_matches_swift_analysis_output() {
    let expected = parse(FIXTURE).expect("fixture parses");
    if let Err(message) = compare("$", &expected, &produced()) {
        panic!("{message}");
    }
}
