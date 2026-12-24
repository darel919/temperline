// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::F4;
use super::sample::{load, store_texels};

const UNLIKE_COLOUR: f32 = 32.0 / 255.0;
const COLUMNS: [isize; 7] = [-5, -3, -1, 0, 1, 3, 5];

struct Lines<'a> {
    luma: &'a [f32],
    cb: &'a [f32],
    cr: &'a [f32],
}

impl<'a> Lines<'a> {
    fn at(planes: [&'a CpuImage; 3], y: isize, field_step: usize) -> Self {
        let [luma, cb, cr] = planes;
        let row = if field_step == 2 {
            (y >> 1) * 4 + (y & 1)
        } else {
            y * 2
        };
        Self {
            luma: luma.clamped_row(row),
            cb: cb.clamped_row(y),
            cr: cr.clamped_row(y),
        }
    }

    #[inline(always)]
    fn colour(&self, x: isize) -> [F4; 3] {
        let length = self.luma.len();
        let luma = F4::gather(
            self.luma,
            std::array::from_fn(|lane| clamp_index((x + lane as isize) * 2, length)),
        );
        [luma, load(self.cb, x), load(self.cr, x)]
    }
}

fn calm(centre: &Lines<'_>, around: &[Option<Lines<'_>>; 5], x: usize) -> [F4; 2] {
    let width = F4::splat(centre.cb.len() as f32);
    let own = centre.colour(x as isize);
    let mut sum = [F4::zero(); 2];
    let mut total = F4::zero();
    for lines in around.iter().flatten() {
        for column in COLUMNS {
            let other = x as isize + column;
            let at = F4::counting(x) + F4::splat(column as f32);
            let outside = F4::either(at.less(F4::zero()), (width - F4::splat(1.0)).less(at));
            let found = lines.colour(other);
            let difference =
                (found[0] - own[0]).abs() + (found[1] - own[1]).abs() + (found[2] - own[2]).abs();
            let likeness = F4::splat(2.0) - F4::splat(2.0) * difference / F4::splat(UNLIKE_COLOUR);
            let weight = F4::select(
                outside,
                F4::zero(),
                likeness.clamp(F4::zero(), F4::splat(1.0)),
            );
            sum = [sum[0] + found[1] * weight, sum[1] + found[2] * weight];
            total = total + weight;
        }
    }
    sum.map(|value| value / total)
}

pub(super) fn calm_colour(planes: [&CpuImage; 3], field_step: usize, targets: [&mut CpuImage; 2]) {
    let [cb, cr] = targets;
    let height = cb.height as isize;
    CpuImage::render_pair(cb, cr, |y, cb, cr| {
        let y = y as isize;
        let centre = Lines::at(planes, y, field_step);
        let around: [_; 5] = std::array::from_fn(|index| {
            let other = y + (index as isize - 2) * field_step as isize;
            (other >= 0 && other < height).then(|| Lines::at(planes, other, field_step))
        });
        let mut texels = vec![0.0; cb.len() * 2];
        store_texels(&mut texels, |x| calm(&centre, &around, x));
        for ((cb, cr), texel) in cb.iter_mut().zip(cr).zip(texels.as_chunks::<2>().0) {
            [*cb, *cr] = *texel;
        }
    });
}
