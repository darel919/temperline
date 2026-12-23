// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::F4;
use super::sample::{indices, load, store};
use crate::PlaneKind;

const SHIFT_PENALTY: f32 = 0.018;

struct Lines<'a> {
    above: &'a [f32],
    below: &'a [f32],
    above3: &'a [f32],
    below3: &'a [f32],
}

fn field_line(y: isize, parity: usize, height: usize) -> isize {
    if y < 0 {
        parity as isize
    } else if y >= height as isize {
        height as isize - 2 + parity as isize
    } else {
        y
    }
}

pub(super) fn spatial_guess(
    woven: &CpuImage,
    parity: usize,
    kind: PlaneKind,
    target: &mut CpuImage,
) {
    let height = target.height;
    target.render(|y, out| {
        if y % 2 == parity {
            out.copy_from_slice(woven.row(y));
            return;
        }
        let line =
            |offset: isize| woven.clamped_row(field_line(y as isize + offset, parity, height));
        let lines = Lines {
            above: line(-1),
            below: line(1),
            above3: line(-3),
            below3: line(3),
        };
        match kind {
            PlaneKind::Luma => store(out, |x| edge_directed(&lines, x as isize)),
            PlaneKind::Chroma => store(out, |x| cubic(&lines, x as isize)),
        }
    });
}

fn best_shift(lines: &Lines<'_>, x: isize) -> [f32; 4] {
    let mut best = F4::splat(f32::INFINITY);
    let mut chosen = F4::zero();
    for shift in -3isize..=3 {
        let mut score = F4::zero();
        for offset in -2..=2 {
            score = score
                + (load(lines.above, x + offset + shift) - load(lines.below, x + offset - shift))
                    .abs();
        }
        score = score + F4::splat(shift.unsigned_abs() as f32 * SHIFT_PENALTY);
        let better = score.less(best);
        best = F4::select(better, score, best);
        chosen = F4::select(better, F4::splat(shift as f32), chosen);
    }
    chosen.array()
}

#[inline(always)]
fn shifted(line: &[f32], x: isize, shifts: [f32; 4], reach: isize) -> F4 {
    let columns = std::array::from_fn(|lane| {
        clamp_index(
            x + lane as isize + reach * shifts[lane] as isize,
            line.len(),
        )
    });
    F4::gather(line, columns)
}

fn edge_directed(lines: &Lines<'_>, x: isize) -> F4 {
    let shift = best_shift(lines, x);
    let near = shifted(lines.above, x, shift, 1) + shifted(lines.below, x, shift, -1);
    let far = shifted(lines.above3, x, shift, 3) + shifted(lines.below3, x, shift, -3);
    let value = (F4::splat(9.0) * near - far) / F4::splat(16.0);
    let columns = indices(x, 1, lines.above.len());
    let upper = F4::gather(lines.above, columns);
    let lower = F4::gather(lines.below, columns);
    let first = shifted(lines.above, x, shift, 1);
    let second = shifted(lines.below, x, shift, -1);
    let low = upper.min(lower).min(first.min(second));
    let high = upper.max(lower).max(first.max(second));
    value.max(low).min(high)
}

fn cubic(lines: &Lines<'_>, x: isize) -> F4 {
    let (upper, lower) = (load(lines.above, x), load(lines.below, x));
    let value = (F4::splat(9.0) * (upper + lower) - load(lines.above3, x) - load(lines.below3, x))
        / F4::splat(16.0);
    value.max(upper.min(lower)).min(upper.max(lower))
}

pub(super) fn smooth_vertical(source: &CpuImage, target: &mut CpuImage) {
    target.render(|y, out| {
        let y = y as isize;
        let (above, centre, below) = (
            source.clamped_row(y - 1),
            source.clamped_row(y),
            source.clamped_row(y + 1),
        );
        store(out, |x| {
            let x = x as isize;
            (load(centre, x) * F4::splat(2.0) + load(above, x) + load(below, x)) * F4::splat(0.25)
        });
    });
}

pub(super) fn downsample(source: &CpuImage, target: &mut CpuImage) {
    target.render(|y, out| {
        let y = y as isize * 2;
        let (top, bottom) = (source.clamped_row(y), source.clamped_row(y + 1));
        store(out, |x| {
            let x = x as isize * 2;
            let pick = |line: &[f32], start| F4::gather(line, indices(start, 2, line.len()));
            (pick(top, x) + pick(top, x + 1) + pick(bottom, x) + pick(bottom, x + 1))
                * F4::splat(0.25)
        });
    });
}
