// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, mix};
use crate::FusionReference;

pub(super) struct StillnessCounts {
    opposite: usize,
    same: usize,
    pub nearest: usize,
}

impl StillnessCounts {
    pub fn decides(&self) -> bool {
        self.opposite >= 2 && self.same >= 1 && self.nearest >= 1
    }
}

pub(super) fn stillness_counts(references: &[FusionReference<'_, CpuImage>]) -> StillnessCounts {
    let distances = || references.iter().map(|item| item.distance.unsigned_abs());
    StillnessCounts {
        opposite: distances().filter(|distance| distance % 2 == 1).count(),
        same: distances().filter(|distance| distance % 2 == 0).count(),
        nearest: distances().filter(|&distance| distance == 1).count(),
    }
}

#[inline]
pub(super) fn bilinear(image: &CpuImage, x: f32, y: f32) -> f32 {
    let (x, y) = (x - 0.5, y - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let (column, row) = (left as isize, top as isize);
    let at = |dx, dy| image.get(column.saturating_add(dx), row.saturating_add(dy));
    let upper = mix(at(0, 0), at(1, 0), x - left);
    let lower = mix(at(0, 1), at(1, 1), x - left);
    mix(upper, lower, y - top)
}

pub(super) fn motion_texel(vectors: &CpuImage, column: isize, row: isize) -> [f32; 3] {
    std::array::from_fn(|channel| vectors.get_channel(column, row, channel))
}

pub(super) fn realness_at(position: f32, parity: usize) -> f32 {
    let distance = position - parity as f32;
    1.0 - (distance - 2.0 * (distance / 2.0 + 0.5).floor()).abs()
}

pub(super) fn smooth_step(low: f32, high: f32, value: f32) -> f32 {
    let amount = ((value - low) / (high - low)).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

pub(super) fn comb_free(
    value: f32,
    [above, below]: [f32; 2],
    spatial: f32,
    still: f32,
    threshold: f32,
) -> f32 {
    let excess = (value - above.max(below)).max(above.min(below) - value);
    let combed = smooth_step(threshold, threshold * 2.0, excess);
    let differs = smooth_step(0.02, 0.08, (value - spatial).abs());
    mix(value, spatial, combed * differs * (1.0 - still))
}
