// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{
    ColourPlan, ColourTableCache, ColourValues, ManualAdjustment, PlannedShot, ShotBoundary,
    ShotCorrection, ShotReason, collect_window,
};
use temperline_model::Rational;

use super::support::{frame, plane, uniform};

fn correction(black: f32) -> ShotCorrection {
    ShotCorrection::new(
        vec![ColourValues {
            black,
            ..ColourValues::default()
        }],
        1.0,
        ShotReason::default(),
    )
}

fn shot(start: f64, black: f32, continuous: bool) -> PlannedShot {
    PlannedShot {
        start,
        duration: 10.0,
        correction: correction(black),
        continuous,
    }
}

fn black_at(plan: &ColourPlan, time: f64) -> f32 {
    plan.values_at(time).black
}

#[test]
fn a_real_cut_switches_at_once() {
    let plan = ColourPlan::new(vec![shot(0.0, -4.0, false), shot(5.0, -8.0, false)]);
    assert_eq!(black_at(&plan, 4.99), -4.0);
    assert_eq!(black_at(&plan, 5.0), -8.0);
}

#[test]
fn a_continuous_shot_change_blends_over_two_seconds() {
    let plan = ColourPlan::new(vec![shot(0.0, -4.0, false), shot(5.0, -8.0, true)]);
    assert_eq!(black_at(&plan, 3.9), -4.0);
    assert_eq!(black_at(&plan, 4.0), -4.0);
    assert!((black_at(&plan, 5.0) - (-6.0)).abs() < 0.001);
    assert_eq!(black_at(&plan, 6.0), -8.0);
}

#[test]
fn plan_reason_drops_no_cast_found_when_a_cast_was_removed() {
    let mut cast = correction(0.0);
    cast.reason.insert(ShotReason::REMOVED_GREEN_TINT);
    cast.reason.insert(ShotReason::NO_CAST_FOUND);
    let plan = ColourPlan::new(vec![PlannedShot {
        start: 0.0,
        duration: 10.0,
        correction: cast,
        continuous: false,
    }]);
    assert!(plan.reason().contains(ShotReason::REMOVED_GREEN_TINT));
    assert!(!plan.reason().contains(ShotReason::NO_CAST_FOUND));
}

#[test]
fn table_for_a_neutral_plan_is_identity() {
    let plan = ColourPlan::default();
    let manual = temperline_colour::ManualAdjustment::new(true);
    let table = plan.table(Rational::new(3, 1), &manual);
    assert_eq!(table, temperline_colour::ColourTable::identity());
}

#[test]
fn boundary_at_a_real_cut_is_its_first_frame() {
    let frames: Vec<_> = (0..10)
        .map(|index| uniform(if index < 5 { 16 } else { 235 }, index))
        .collect();
    let boundary = ShotBoundary::between_frames(0.0, 0.4, &frames);
    assert_eq!(
        boundary,
        ShotBoundary {
            start: 0.2,
            continuous: false
        }
    );
}

#[test]
fn boundary_without_a_cut_is_continuous_at_the_midpoint() {
    let frames: Vec<_> = (0..8)
        .map(|index| uniform(100 + index as u8, index))
        .collect();
    let boundary = ShotBoundary::between_frames(0.0, 0.4, &frames);
    assert_eq!(
        boundary,
        ShotBoundary {
            start: 0.2,
            continuous: true
        }
    );
}

#[test]
fn collect_window_stops_at_the_first_frame_past_the_window() {
    let frames = (0..200).map(|index| Ok::<_, ()>(frame(plane(2, 2, |_, _| 0), 128, 128, index)));
    let kept = collect_window(frames, 0.0, 1.0).expect("no error");
    assert_eq!(kept.len(), 26);
}

#[test]
fn collect_window_skips_frames_before_the_window() {
    let frames = (0..100).map(|index| Ok::<_, ()>(uniform(100, index)));
    let kept = collect_window(frames, 1.0, 2.0).expect("no error");
    assert_eq!(
        kept.first().map(|frame| frame.presentation_time),
        Some(Rational::new(25, 25))
    );
}

#[test]
fn collect_window_propagates_a_read_error() {
    let frames = [Ok(uniform(100, 0)), Err("damaged"), Ok(uniform(100, 2))];
    assert_eq!(collect_window(frames, 0.0, 1.0).err(), Some("damaged"));
}

#[test]
fn cached_table_matches_a_fresh_bake_and_follows_manual_changes() {
    let plan = ColourPlan::new(vec![PlannedShot {
        start: 0.0,
        duration: 10.0,
        correction: correction(-4.0),
        continuous: false,
    }]);
    let at = Rational::new(1, 1);
    let neutral = ManualAdjustment::new(true);
    let mut cache = ColourTableCache::new(plan.clone(), neutral);
    assert_eq!(cache.table(at), &plan.table(at, &neutral));

    let brighter = ManualAdjustment {
        brightness: 1.0,
        ..neutral
    };
    cache.set_manual(brighter);
    assert_eq!(cache.table(at), &plan.table(at, &brighter));
}
