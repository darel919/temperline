// SPDX-License-Identifier: AGPL-3.0-only

pub mod support;

use support::footage::{PAL, plane, video_frame};
use support::render::{configuration, pictures, run};
use temperline_gpu::EngineError;
use temperline_model::{ScanType, VideoFrame};

fn panning_with_uneven_fields(count: usize) -> Vec<VideoFrame> {
    let (width, height) = (PAL.width, PAL.height);
    (0..count)
        .map(|index| {
            let luma = plane(width, height, |x, y| {
                let field = 2 * index + y % 2;
                let ramp = (x + 3 * field) % 64;
                (64 + ramp.min(64 - ramp) + 8 * (y % 2)) as u8
            });
            let grey = plane(width / 2, height / 2, |_, _| 128);
            video_frame(luma, grey.clone(), grey, index)
        })
        .collect()
}

#[test]
fn uneven_fields_do_not_stripe_a_panning_picture() -> Result<(), EngineError> {
    let frames = panning_with_uneven_fields(12);
    let rendered = pictures(&run(&frames, configuration(PAL, PAL, ScanType::TopFirst))?);
    let width = PAL.width;
    let mut total = 0.0;
    let mut counted = 0.0;
    for picture in &rendered[6..18] {
        for y in 8..PAL.height - 8 {
            for x in 64..width - 64 {
                let at = |row: usize| f64::from(picture.luma[row * width + x]);
                total += (at(y) - (at(y - 1) + at(y + 1)) / 2.0).abs();
                counted += 1.0;
            }
        }
    }
    let striping = total / counted;
    assert!(striping < 2.5, "lines alternate by {striping} codes");
    Ok(())
}
