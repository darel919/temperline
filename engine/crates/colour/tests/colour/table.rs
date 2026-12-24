// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{ColourTable, ColourValues, ManualAdjustment, Vec2};

type Rgb = [f32; 3];

fn at(table: &ColourTable, y: usize, cb: usize, cr: usize) -> Rgb {
    table.entry(y, cb, cr).unwrap_or_default()
}

fn strong_values() -> ColourValues {
    ColourValues {
        black: -10.0,
        white: 15.0,
        gamma: 0.9,
        contrast: 1.1,
        colour: 1.2,
        shadow_tint: Vec2::new(0.03, -0.02),
        mid_tint: Vec2::new(-0.02, 0.03),
        highlight_tint: Vec2::new(0.01, 0.01),
    }
}

fn chroma(value: Rgb) -> f32 {
    let (cb, cr) = (value[1] - 0.5, value[2] - 0.5);
    (cb * cb + cr * cr).sqrt()
}

fn hue_difference(first: Rgb, second: Rgb) -> f64 {
    let first_hue = f64::from(first[2] - 0.5).atan2(f64::from(first[1] - 0.5));
    let second_hue = f64::from(second[2] - 0.5).atan2(f64::from(second[1] - 0.5));
    let difference = (first_hue - second_hue).abs() * 180.0 / std::f64::consts::PI;
    difference.min(360.0 - difference)
}

fn neutral() -> ManualAdjustment {
    ManualAdjustment::neutral()
}

#[test]
fn identity_table_is_indexed_y_then_cb_then_cr() {
    let table = ColourTable::identity();
    assert_eq!(ColourTable::SIZE, 33);
    assert_eq!(table.values.len(), 33 * 33 * 33);
    assert_eq!(at(&table, 0, 0, 0), [0.0, 0.0, 0.0]);
    assert_eq!(at(&table, 32, 32, 32), [1.0, 1.0, 1.0]);
    assert_eq!(at(&table, 5, 7, 9), [5.0 / 32.0, 7.0 / 32.0, 9.0 / 32.0]);
    assert_eq!(table.values[5 + 33 * (7 + 33 * 9)], at(&table, 5, 7, 9));
}

#[test]
fn auto_colour_off_with_zero_sliders_is_exact_identity() {
    let manual = ManualAdjustment::new(false);
    assert_eq!(
        ColourTable::bake(strong_values(), &manual),
        ColourTable::identity()
    );
}

#[test]
fn zero_amount_is_exact_identity() {
    let manual = ManualAdjustment {
        amount: 0.0,
        ..ManualAdjustment::new(true)
    };
    assert_eq!(
        ColourTable::bake(strong_values(), &manual),
        ColourTable::identity()
    );
}

#[test]
fn neutral_auto_and_neutral_manual_is_exact_identity() {
    assert_eq!(
        ColourTable::bake(ColourValues::default(), &neutral()),
        ColourTable::identity()
    );
}

#[test]
fn green_tint_pushes_mid_grey_towards_magenta() {
    let values = ColourValues {
        mid_tint: Vec2::new(-0.03, -0.03),
        ..ColourValues::default()
    };
    let output = at(&ColourTable::bake(values, &neutral()), 16, 16, 16);
    assert!(output[1] > 0.5);
    assert!(output[2] > 0.5);
}

#[test]
fn blue_tint_pushes_mid_grey_towards_warm() {
    let values = ColourValues {
        mid_tint: Vec2::new(0.03, -0.03),
        ..ColourValues::default()
    };
    let output = at(&ColourTable::bake(values, &neutral()), 16, 16, 16);
    assert!(output[1] < 0.5);
    assert!(output[2] > 0.5);
}

#[test]
fn contrast_spreads_luma_around_the_middle() {
    let values = ColourValues {
        contrast: 1.12,
        ..ColourValues::default()
    };
    let table = ColourTable::bake(values, &neutral());
    assert!(at(&table, 8, 16, 16)[0] < 8.0 / 32.0);
    assert!(at(&table, 24, 16, 16)[0] > 24.0 / 32.0);
    assert!((at(&table, 16, 16, 16)[0] - 0.5).abs() < 0.01);
}

#[test]
fn colour_boost_preserves_hue() {
    let input: Rgb = [16.0 / 32.0, 13.0 / 32.0, 19.0 / 32.0];
    let values = ColourValues {
        colour: 1.25,
        ..ColourValues::default()
    };
    let after = at(&ColourTable::bake(values, &neutral()), 16, 13, 19);
    assert!(chroma(after) > chroma(input));
    assert!(hue_difference(input, after) < 10.0);
}

#[test]
fn extreme_corrections_stay_finite_and_in_range() {
    let values = ColourValues {
        black: -14.0,
        white: 22.0,
        gamma: 0.85,
        contrast: 1.12,
        colour: 1.25,
        shadow_tint: Vec2::new(0.05, 0.05),
        mid_tint: Vec2::new(-0.05, 0.05),
        highlight_tint: Vec2::new(0.05, -0.05),
    };
    let table = ColourTable::bake(values, &neutral());
    for entry in &table.values {
        for channel in entry {
            assert!(channel.is_finite());
            assert!((-0.01..=1.01).contains(channel));
        }
    }
}

#[test]
fn manual_brightness_raises_mid_grey() {
    let manual = ManualAdjustment {
        brightness: 1.0,
        ..ManualAdjustment::new(false)
    };
    let table = ColourTable::bake(ColourValues::default(), &manual);
    assert!(at(&table, 16, 16, 16)[0] > 0.5);
}

#[test]
fn manual_contrast_spreads_luma() {
    let manual = ManualAdjustment {
        contrast: 1.0,
        ..ManualAdjustment::new(false)
    };
    let table = ColourTable::bake(ColourValues::default(), &manual);
    assert!(at(&table, 8, 16, 16)[0] < 8.0 / 32.0);
    assert!(at(&table, 24, 16, 16)[0] > 24.0 / 32.0);
}

#[test]
fn manual_warmth_warms_neutral_grey() {
    let manual = ManualAdjustment {
        warmth: 1.0,
        ..ManualAdjustment::new(false)
    };
    let output = at(
        &ColourTable::bake(ColourValues::default(), &manual),
        16,
        16,
        16,
    );
    assert!(output[2] > 0.5);
    assert!(output[1] < 0.5);
}

#[test]
fn manual_colour_saturates() {
    let input: Rgb = [16.0 / 32.0, 13.0 / 32.0, 19.0 / 32.0];
    let manual = ManualAdjustment {
        colour: 1.0,
        ..ManualAdjustment::new(false)
    };
    let table = ColourTable::bake(ColourValues::default(), &manual);
    assert!(chroma(at(&table, 16, 13, 19)) > chroma(input));
}

#[test]
fn amount_scales_the_automatic_correction() {
    let values = ColourValues {
        mid_tint: Vec2::new(-0.03, -0.03),
        ..ColourValues::default()
    };
    let full = ColourTable::bake(
        values,
        &ManualAdjustment {
            amount: 1.0,
            ..neutral()
        },
    );
    let half = ColourTable::bake(
        values,
        &ManualAdjustment {
            amount: 0.5,
            ..neutral()
        },
    );
    let full_shift = at(&full, 16, 16, 16)[1] - 0.5;
    let half_shift = at(&half, 16, 16, 16)[1] - 0.5;
    assert!(full_shift > 0.0);
    assert!(half_shift > 0.0);
    assert!(half_shift < full_shift);
}

#[test]
fn a_negligible_correction_keeps_saturated_colours() {
    let values = ColourValues {
        contrast: 1.0001,
        ..ColourValues::default()
    };
    let table = ColourTable::bake(values, &neutral());
    for (y, cb, cr) in [(12, 12, 24), (16, 12, 12), (12, 22, 14)] {
        let output = at(&table, y, cb, cr);
        for (actual, index) in output.into_iter().zip([y, cb, cr]) {
            assert!((actual - index as f32 / 32.0).abs() < 1.0 / 255.0);
        }
    }
}

#[test]
fn a_negligible_tint_leaves_grey_alone() {
    let values = ColourValues {
        mid_tint: Vec2::new(1e-6, 0.0),
        ..ColourValues::default()
    };
    let output = at(&ColourTable::bake(values, &neutral()), 16, 16, 16);
    assert!((output[1] - 0.5).abs() < 0.0005);
    assert!((output[2] - 0.5).abs() < 0.0005);
}

#[test]
fn mid_tint_does_not_reach_displayed_white() {
    let white = |values| at(&ColourTable::bake(values, &neutral()), 30, 16, 16);
    let mid = white(ColourValues {
        mid_tint: Vec2::new(0.03, -0.03),
        ..ColourValues::default()
    });
    let shadow = white(ColourValues {
        shadow_tint: Vec2::new(0.03, -0.03),
        ..ColourValues::default()
    });
    assert_eq!(mid, shadow);
}
