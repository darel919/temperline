// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::F4;
use super::motion_at::MotionGrid;
use super::sample::{Axis, load, store};
use crate::DetailObservation;

const CORRECTION_STEP: f32 = 1.0;
const CAUTION: f32 = 0.5;

fn contribution(
    observation: &DetailObservation<'_, CpuImage>,
    source: [F4; 2],
    grid: &mut Option<([usize; 2], MotionGrid)>,
) -> (F4, F4) {
    let mut position = source;
    if let Some(vectors) = observation.vectors {
        let size = [vectors.width, vectors.height];
        let shared = match *grid {
            Some((known, shared)) if known == size => shared,
            _ => MotionGrid::new(vectors, source[0], source[1]),
        };
        *grid = Some((size, shared));
        let [motion_x, motion_y, _] = shared.read(vectors);
        position = [position[0] + motion_x, position[1] + motion_y];
    }
    let [across, down] = position;
    let residual = observation.residual;
    let first = F4::splat(observation.parity as f32 + 0.5);
    let row = ((down - first) / F4::splat(2.0)).round();
    let closeness =
        (F4::splat(1.0) - (down - (row * F4::splat(2.0) + first)).abs()).max(F4::zero());
    let beyond = F4::either(
        row.less(F4::zero()),
        F4::splat(residual.height as f32 - 1.0).less(row),
    );
    let aside = F4::either(
        across.less(F4::zero()),
        F4::splat(residual.width as f32).less(across),
    );
    let missed = F4::either(beyond, aside);
    let columns = Axis::new(across, residual.width);
    let rows = row
        .array()
        .map(|row| clamp_index(row as isize, residual.height));
    let (texels, _) = residual.data.as_chunks::<2>();
    let (left, right) = columns.span.corners();
    let [low_value, low_trust, high_value, high_trust] =
        F4::transpose(std::array::from_fn(|lane| {
            let start = rows[lane] * residual.width;
            F4::pairs(&texels[start + left[lane]], &texels[start + right[lane]])
        }));
    let value = low_value.mix(high_value, columns.fraction);
    let trust = low_trust.mix(high_trust, columns.fraction);
    (
        F4::select(missed, F4::zero(), closeness * trust),
        F4::select(missed, F4::zero(), value),
    )
}

pub(super) fn detail_correct(
    estimate: &CpuImage,
    observations: &[DetailObservation<'_, CpuImage>],
    factor: [f32; 2],
    target: &mut CpuImage,
) {
    target.render(|y, out| {
        let line = estimate.row(y);
        let down = F4::splat((y as f32 + 0.5) / factor[1]);
        store(out, |x| {
            let across = (F4::counting(x) + F4::splat(0.5)) / F4::splat(factor[0]);
            let (mut sum, mut total) = (F4::zero(), F4::splat(CAUTION));
            let mut grid = None;
            for observation in observations {
                let (weight, found) = contribution(observation, [across, down], &mut grid);
                sum = sum + weight * found;
                total = total + weight;
            }
            load(line, x as isize) + F4::splat(CORRECTION_STEP) * sum / total
        });
    });
}
