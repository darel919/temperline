// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Plane, Raster, Rational, VideoFrame};

pub const PAL: Raster = Raster::new(720, 576);

pub fn frame_period() -> Rational {
    Rational::new(1, 25)
}

pub fn plane(width: usize, height: usize, sample: impl Fn(usize, usize) -> u8) -> Plane {
    let samples = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Plane {
        width,
        height,
        samples: samples.map(|(x, y)| sample(x, y)).collect(),
    }
}

pub fn video_frame(luma: Plane, cb: Plane, cr: Plane, index: usize) -> VideoFrame {
    VideoFrame {
        luma,
        cb,
        cr,
        presentation_time: Rational::new(index as i64, 25),
        top_field_first: true,
        repeat_first_field: false,
        is_progressive: false,
        is_damaged: false,
    }
}

pub fn chart(raster: Raster, count: usize, panning: usize) -> Vec<VideoFrame> {
    let (width, height) = (raster.width, raster.height);
    (0..count)
        .map(|index| {
            let shift = panning * index;
            let luma = plane(width, height, |x, y| {
                let ramp = (x + shift) % 96;
                (if y % 2 == 0 { 32 + ramp } else { 200 - ramp }) as u8
            });
            let cb = plane(width / 2, height / 2, |x, _| {
                (116 + ((x + shift / 2) / 4) % 24) as u8
            });
            let cr = plane(width / 2, height / 2, |_, y| (116 + (y / 4) % 24) as u8);
            video_frame(luma, cb, cr, index)
        })
        .collect()
}
