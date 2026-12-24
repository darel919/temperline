// SPDX-License-Identifier: AGPL-3.0-only

use super::image::CpuImage;
use super::lanes::F4;
use super::motion_at::motion_at;
use super::sample::{Axis, gaussian, load, sample, store_texels};
use crate::ResidualParameters;

const BLOCK_AGREEMENT: f32 = 9.0 / 255.0;

struct Residual<'a> {
    estimate: &'a CpuImage,
    field: &'a CpuImage,
    vectors: Option<&'a CpuImage>,
    factor: [f32; 2],
}

impl Residual<'_> {
    fn expected(&self, x: F4, y: F4) -> F4 {
        let at = |position: F4, axis: usize, length: usize| {
            Axis::new(position * F4::splat(self.factor[axis]), length)
        };
        let columns = at(x, 0, self.estimate.width);
        let rows = at(y, 1, self.estimate.height);
        sample(self.estimate, &columns, &rows)
    }

    fn at(&self, x: usize, line: usize) -> [F4; 2] {
        let recorded = [
            F4::counting(x) + F4::splat(0.5),
            F4::splat(line as f32 + 0.5),
        ];
        let mut position = recorded;
        let mut error = F4::zero();
        if let Some(vectors) = self.vectors {
            for _ in 0..2 {
                let [motion_x, motion_y, found] = motion_at(vectors, position[0], position[1]);
                position = [recorded[0] - motion_x, recorded[1] - motion_y];
                error = found;
            }
        }
        let [across, down] = position;
        let before = F4::either(across.less(F4::zero()), down.less(F4::zero()));
        let after = F4::either(
            F4::splat(self.field.width as f32).less(across),
            F4::splat(self.field.height as f32).less(down),
        );
        let outside = F4::either(before, after);
        let block = error / F4::splat(BLOCK_AGREEMENT);
        let weight = match self.vectors {
            Some(_) => gaussian((F4::zero() - block) * block),
            None => F4::splat(1.0),
        };
        let found = load(self.field.row(line), x as isize) - self.expected(across, down);
        [
            F4::select(outside, F4::zero(), found),
            F4::select(outside, F4::zero(), weight),
        ]
    }
}

pub(super) fn detail_residual(
    estimate: &CpuImage,
    field: &CpuImage,
    vectors: Option<&CpuImage>,
    parameters: &ResidualParameters,
    residual: &mut CpuImage,
) {
    let work = Residual {
        estimate,
        field,
        vectors,
        factor: [parameters.factor_x, parameters.factor_y],
    };
    residual.render(|y, out| {
        let line = (y * 2 + parameters.parity).min(field.height - 1);
        store_texels(out, |x| work.at(x, line));
    });
}
