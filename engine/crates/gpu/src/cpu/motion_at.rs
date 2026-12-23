// SPDX-License-Identifier: AGPL-3.0-only

use super::image::CpuImage;
use super::lanes::{F4, LANES};
use super::sample::{Axis, is_uniform};

const CHANNELS: usize = 4;

#[inline(always)]
pub(super) fn motion_at(vectors: &CpuImage, x: F4, y: F4) -> [F4; 3] {
    let grid = |value: F4| (value - F4::splat(4.0)) / F4::splat(8.0) + F4::splat(0.5);
    let across = Axis::new(grid(x), vectors.width);
    let down = Axis::new(grid(y), vectors.height);
    let (texels, _) = vectors.data.as_chunks::<CHANNELS>();
    let corner = |rows: &[usize; LANES], columns: &[usize; LANES]| {
        if is_uniform(rows) && is_uniform(columns) {
            let texel = texels[rows[0] * vectors.width + columns[0]];
            return texel.map(F4::splat);
        }
        F4::transpose(std::array::from_fn(|lane| {
            F4::load(&texels[rows[lane] * vectors.width + columns[lane]])
        }))
    };
    let ((left, right), (top, bottom)) = (across.span.corners(), down.span.corners());
    let top_left = corner(&top, &left);
    let top_right = corner(&top, &right);
    let bottom_left = corner(&bottom, &left);
    let bottom_right = corner(&bottom, &right);
    std::array::from_fn(|channel| {
        let top = top_left[channel].mix(top_right[channel], across.fraction);
        let bottom = bottom_left[channel].mix(bottom_right[channel], across.fraction);
        top.mix(bottom, down.fraction)
    })
}
