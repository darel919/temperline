// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::stabilisation::MotionPathBuilder;
use temperline_model::{DisplayShape, Plane, Raster, Rational, ScanType, VideoFrame};

fn frame(index: i64) -> VideoFrame {
    let luma = Plane::filled(720, 576, 128);
    VideoFrame {
        cb: Plane::filled(360, 288, 128),
        cr: Plane::filled(360, 288, 128),
        luma,
        presentation_time: Rational::new(index, 25),
        top_field_first: true,
        repeat_first_field: false,
        is_progressive: false,
        is_damaged: false,
    }
}

#[test]
fn each_interlaced_frame_contributes_two_fields_half_a_frame_apart() {
    let mut builder = MotionPathBuilder::new(
        Raster::new(720, 576),
        DisplayShape::FourByThree,
        Rational::new(25, 1),
        ScanType::TopFirst,
    );
    for index in 0..20 {
        builder.push(&frame(index));
    }
    let analysis = builder.finish();
    let times = analysis.path.times();
    assert_eq!(times.len(), 40);
    assert!((times[1] - times[0] - 0.5 / 25.0).abs() < 1e-12);
    assert!((times[2] - times[1] - 0.5 / 25.0).abs() < 1e-12);
    assert!((analysis.display_aspect - 768.0 / 576.0).abs() < 1e-6);
}
