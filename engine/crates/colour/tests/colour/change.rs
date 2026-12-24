// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{ChangeKind, ColourValues};

fn kinds(values: &ColourValues, amount: f64) -> Vec<ChangeKind> {
    values
        .changes(amount)
        .iter()
        .map(|change| change.kind)
        .collect()
}

fn percents(values: &ColourValues, amount: f64) -> Vec<f64> {
    values
        .changes(amount)
        .iter()
        .map(|change| change.percent)
        .collect()
}

#[test]
fn changes_list_only_what_auto_colour_actually_moves() {
    let values = ColourValues {
        black: -5.1,
        contrast: 1.06,
        colour: 1.2,
        ..ColourValues::default()
    };

    assert_eq!(
        kinds(&values, 100.0),
        vec![ChangeKind::Blacks, ChangeKind::Contrast, ChangeKind::Colour]
    );
    assert_eq!(percents(&values, 100.0), vec![-2.0, 6.0, 20.0]);
    assert_eq!(percents(&values, 50.0), vec![-1.0, 3.0, 10.0]);
    assert!(values.changes(0.0).is_empty());
}

#[test]
fn removing_a_cast_reads_as_a_warmth_and_tint_change() {
    let cooled = ColourValues {
        mid_tint: temperline_colour::Vec2::new(-0.01, 0.01),
        ..ColourValues::default()
    };
    let less_green = ColourValues {
        mid_tint: temperline_colour::Vec2::new(-0.01, -0.01),
        ..ColourValues::default()
    };

    assert_eq!(kinds(&cooled, 100.0), vec![ChangeKind::Warmth]);
    assert_eq!(percents(&cooled, 100.0), vec![-50.0]);
    assert_eq!(kinds(&less_green, 100.0), vec![ChangeKind::GreenTint]);
    assert_eq!(percents(&less_green, 100.0), vec![-50.0]);
}
