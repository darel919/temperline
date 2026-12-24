// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::stabilisation::{
    CameraPath, MeasuredField, RigidMotion, StabilisationPlan, Vec2,
};
use temperline_model::Plane;

const WIDTH: usize = 720;
const HEIGHT: usize = 576;

fn textured(shift_x: i64, shift_y: i64) -> Plane {
    let mut samples = vec![0_u8; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let u = (x as i64 - shift_x) as f64;
            let v = (y as i64 - shift_y) as f64;
            let value = 128.0
                + 50.0 * (u * 0.061 + v * 0.017).sin()
                + 40.0 * (v * 0.083 - u * 0.029).sin()
                + 30.0 * ((u + v) * 0.047).sin();
            samples[y * WIDTH + x] = value.round().clamp(0.0, 255.0) as u8;
        }
    }
    Plane {
        width: WIDTH,
        height: HEIGHT,
        samples,
    }
}

fn flat(value: u8) -> Plane {
    Plane::filled(WIDTH, HEIGHT, value)
}

fn field(luma: Plane, index: usize) -> MeasuredField {
    MeasuredField {
        luma,
        parity: None,
        time: index as f64 / 25.0,
    }
}

fn path_of(shifts: &[(i64, i64)]) -> CameraPath {
    let mut path = CameraPath::new(1.0);
    let fields: Vec<MeasuredField> = shifts
        .iter()
        .enumerate()
        .map(|(index, &(x, y))| field(textured(x, y), index))
        .collect();
    path.add(&fields);
    path
}

fn jerk(positions: &[f64]) -> f64 {
    let changes: Vec<f64> = (1..positions.len() - 1)
        .map(|index| {
            (positions[index + 1] - positions[index]) - (positions[index] - positions[index - 1])
        })
        .collect();
    let squares: f64 = changes.iter().map(|change| change * change).sum();
    (squares / changes.len() as f64).sqrt()
}

#[test]
fn shake_is_measured_and_cancelled() {
    let shifts: Vec<(i64, i64)> = (0..40)
        .map(|index| if index % 2 == 0 { (8, -4) } else { (-8, 4) })
        .collect();
    let plan = StabilisationPlan::new(&path_of(&shifts), 100.0, 1.25);
    let first = plan
        .correction(20.0 / 25.0)
        .expect("correction at frame 20");
    let second = plan
        .correction(21.0 / 25.0)
        .expect("correction at frame 21");
    assert!((f64::from(second.x - first.x) * 720.0 - 16.0).abs() < 2.0);
    assert!((f64::from(second.y - first.y) * 576.0 + 8.0).abs() < 2.0);
    assert!((f64::from(first.zoom) - 1.037).abs() < 0.001);
}

#[test]
fn correction_never_leaves_the_cropped_picture() {
    let shifts: Vec<(i64, i64)> = (0..30)
        .map(|index| (if index % 6 < 3 { 36 } else { -36 }, 0))
        .collect();
    let plan = StabilisationPlan::new(&path_of(&shifts), 100.0, 1.25);
    for index in 0..30 {
        let Some(correction) = plan.correction(index as f64 / 25.0) else {
            continue;
        };
        let margin = (1.0 - 1.0 / correction.zoom) / 2.0;
        assert!(correction.x.abs() + correction.angle.abs() / (2.0 * 1.25) <= margin + 1e-5);
        assert!(correction.y.abs() + correction.angle.abs() * 1.25 / 2.0 <= margin + 1e-5);
    }
}

#[test]
fn motion_beyond_the_search_window_stays_inside_the_picture() {
    for shift in [(0, 44), (0, -44), (44, 0), (-44, 0)] {
        let measured = path_of(&[(0, 0), shift]);
        assert_eq!(measured.times().len(), 2);
    }
}

#[test]
fn shake_bigger_than_the_crop_is_never_made_jerkier() {
    let shifts: Vec<(i64, i64)> = (0..80)
        .map(|index| {
            let phase = index as f64 * 2.0 * std::f64::consts::PI / 11.0;
            ((24.0 * phase.sin()).round() as i64, 0)
        })
        .collect();
    let plan = StabilisationPlan::new(&path_of(&shifts), 100.0 / 3.0, 1.25);
    let steadied: Vec<f64> = shifts
        .iter()
        .enumerate()
        .map(|(index, &(x, _))| {
            let correction_x = plan
                .correction(index as f64 / 25.0)
                .map_or(0.0, |c| f64::from(c.x));
            x as f64 + correction_x * 720.0
        })
        .collect();
    let raw: Vec<f64> = shifts.iter().map(|&(x, _)| x as f64).collect();
    assert!(jerk(&steadied) < 0.8 * jerk(&raw));
}

#[test]
fn a_field_that_cannot_be_measured_does_not_stop_the_pan() {
    let mut fields: Vec<MeasuredField> = (0..20)
        .map(|index| field(textured(index as i64 * 12, 0), index))
        .collect();
    fields[10].luma = flat(128);
    let mut measured = CameraPath::new(1.0);
    measured.add(&fields);
    let x = measured.x();
    for index in 1..20 {
        assert!((f64::from(x[index] - x[index - 1]) * 720.0 - 12.0).abs() < 2.0);
    }
}

#[test]
fn a_run_of_unmeasured_fields_does_not_kink_the_pan_after_it() {
    let step = RigidMotion {
        shift: Vec2::new(7.2, 0.0),
        ..RigidMotion::default()
    };
    let two_steps = RigidMotion {
        shift: Vec2::new(14.4, 0.0),
        ..RigidMotion::default()
    };
    let batches: Vec<Vec<Option<RigidMotion>>> = vec![
        vec![],
        vec![None],
        vec![None, None],
        vec![Some(step), Some(two_steps)],
        vec![Some(step), Some(two_steps)],
    ];
    let mut path = CameraPath::new(1.0);
    let size = Vec2::new(720.0, 576.0);
    for (index, motions) in batches.iter().enumerate() {
        path.append(motions, size, index as f64 / 25.0);
    }
    let x = path.x();
    assert!((f64::from(x[3] - x[2]) - 0.01).abs() < 0.001);
    assert!((f64::from(x[4] - x[3]) - 0.01).abs() < 0.001);
}

#[test]
fn shake_the_blocks_disagree_on_is_left_as_shot() {
    let mut path = CameraPath::new(1.0);
    let size = Vec2::new(720.0, 576.0);
    for index in 0..400 {
        let shift = Vec2::new(if index % 2 == 0 { 4.0 } else { -4.0 }, 0.0);
        let support = if index < 200 { 0.9 } else { 0.2 };
        let motion = RigidMotion {
            shift,
            support,
            ..RigidMotion::default()
        };
        let motions: Vec<Option<RigidMotion>> = if index == 0 {
            vec![]
        } else {
            vec![Some(motion)]
        };
        path.append(&motions, size, index as f64 / 50.0);
    }
    let plan = StabilisationPlan::new(&path, 100.0, 1.25);
    let agreed = plan
        .correction(2.0)
        .expect("correction inside the agreeing run");
    let disputed = plan
        .correction(6.0)
        .expect("correction inside the disputed run");
    assert!(f64::from(agreed.x).abs() * 720.0 > 1.0);
    assert!(f64::from(disputed.x).abs() * 720.0 < 0.1);
}

#[test]
fn zero_strength_changes_nothing() {
    let plan = StabilisationPlan::new(&path_of(&[(0, 0), (4, 4)]), 0.0, 1.25);
    assert!(plan.correction(0.0).is_none());
}

#[test]
fn default_strength_is_fifteen_percent_of_full() {
    let path = path_of(&[(0, 0), (4, 4), (0, 0), (4, 4)]);
    let crop = |strength| {
        let plan = StabilisationPlan::new(&path, strength, 1.25);
        plan.correction(0.0)
            .map_or(1.0, |correction| correction.zoom)
            - 1.01
    };
    let share = crop(StabilisationPlan::DEFAULT_STRENGTH) / crop(100.0);
    assert!((share - 0.15).abs() < 0.001, "{share}");
}
