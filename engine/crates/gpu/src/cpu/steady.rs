// SPDX-License-Identifier: AGPL-3.0-only

use super::image::CpuImage;
use super::lanes::{F4, LANES};
use super::motion_at::motion_at;
use super::sample::{Axis, load, realness, sample, sample_at, store_texels};
use crate::SteadyReference;

const MATCHED_BLOCK: f32 = 0.04;
const MATCHED_LUMA: f32 = 0.05;
const SAME_PAINT: f32 = 12.0 / 255.0;
const CORNERS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
const CHANNELS: usize = 4;

pub(super) fn begin_steady(chroma: [&CpuImage; 2], accumulator: &mut CpuImage) {
    let [cb, cr] = chroma;
    accumulator.render_unrounded(|y, out| {
        for ((texel, &cb), &cr) in out
            .as_chunks_mut::<CHANNELS>()
            .0
            .iter_mut()
            .zip(cb.row(y))
            .zip(cr.row(y))
        {
            *texel = [cb, cr, 1.0, 0.0];
        }
    });
}

fn neighbourhood(plane: &CpuImage, x: usize, y: usize) -> F4 {
    let mut sum = F4::zero();
    for corner in CORNERS {
        let [dx, dy] = corner.map(|value| value as isize * 2 - 1);
        sum = sum + load(plane.clamped_row(y as isize + dy), x as isize + dx);
    }
    sum / F4::splat(4.0)
}

fn colour_around(cb: &CpuImage, cr: &CpuImage, x: F4, y: F4) -> [F4; 2] {
    let shifted = |position: F4, length: usize| {
        [-1.0f32, 1.0].map(|offset| Axis::new(position + F4::splat(offset), length))
    };
    let across = shifted(x, cb.width);
    let down = shifted(y, cb.height);
    let mut sum = [F4::zero(); 2];
    for corner in CORNERS {
        let [dx, dy] = corner.map(|value| value as usize);
        sum = [
            sum[0] + sample(cb, &across[dx], &down[dy]),
            sum[1] + sample(cr, &across[dx], &down[dy]),
        ];
    }
    sum.map(|value| value / F4::splat(4.0))
}

fn luma_difference(
    current: &CpuImage,
    reference: &CpuImage,
    position: [F4; 2],
    shift: [F4; 2],
) -> F4 {
    let around = |position: F4| [0.0, 4.0].map(|step| position + F4::splat(step) - F4::splat(2.0));
    let (x, y) = (around(position[0]), around(position[1]));
    let here = x.map(|x| Axis::new(x, current.width));
    let there = x.map(|x| Axis::new(x + shift[0], reference.width));
    let lines = y.map(|y| Axis::new(y, current.height));
    let moved = y.map(|y| Axis::new(y + shift[1], reference.height));
    let mut sum = F4::zero();
    for corner in CORNERS {
        let [dx, dy] = corner.map(|value| value as usize);
        let found = sample(reference, &there[dx], &moved[dy]);
        sum = sum + (sample(current, &here[dx], &lines[dy]) - found).abs();
    }
    sum / F4::splat(4.0)
}

fn weigh(
    current: &CpuImage,
    reference: &SteadyReference<'_, CpuImage>,
    [x, y]: [F4; 2],
    around: [F4; 2],
) -> Option<(F4, [F4; 2])> {
    let two = F4::splat(2.0);
    let [motion_x, motion_y, error] = motion_at(reference.vectors, x * two, y * two);
    let (shifted_x, shifted_y) = (x + motion_x / two, y + motion_y / two);
    let [luma, cb, cr] = reference.planes;
    let borrowed = [
        sample_at(cb, shifted_x, shifted_y),
        sample_at(cr, shifted_x, shifted_y),
    ];
    let found = colour_around(cb, cr, shifted_x, shifted_y);
    let mut difference = F4::zero();
    for i in 0..2 {
        difference = difference
            + ((found[i] - around[i]).abs() + (borrowed[i] - around[i]).abs() * F4::splat(0.5));
    }
    let paint = (two - difference / F4::splat(SAME_PAINT)).clamp(F4::zero(), F4::splat(1.0));
    let paints = paint.array();
    if paints == [0.0; LANES] {
        return None;
    }
    let block = error / F4::splat(MATCHED_BLOCK);
    let local = luma_difference(current, luma, [x * two, y * two], [motion_x, motion_y])
        / F4::splat(MATCHED_LUMA);
    let real =
        F4::splat(0.5) + F4::splat(0.5) * realness(shifted_y - F4::splat(0.5), reference.parity);
    let exponent = ((F4::zero() - block) * block - local * local).array();
    let close = F4::new(std::array::from_fn(|lane| {
        if paints[lane] == 0.0 {
            0.0
        } else {
            exponent[lane].exp()
        }
    }));
    Some((paint * close * real * F4::splat(reference.weight), borrowed))
}

pub(super) fn accumulate_steady(
    current: [&CpuImage; 3],
    reference: &SteadyReference<'_, CpuImage>,
    previous: &CpuImage,
    accumulator: &mut CpuImage,
) {
    let [luma, cb, cr] = current;
    accumulator.render_unrounded(|y, out| {
        let (earlier, _) = previous.row(y).as_chunks::<CHANNELS>();
        let width = earlier.len();
        store_texels(out, |x| {
            let [mut blue, mut red, mut total, unused] =
                F4::transpose(std::array::from_fn(|lane| {
                    F4::load(&earlier[(x + lane).min(width - 1)])
                }));
            let position = [F4::counting(x) + F4::splat(0.5), F4::splat(y as f32 + 0.5)];
            let around = [neighbourhood(cb, x, y), neighbourhood(cr, x, y)];
            if let Some((weight, borrowed)) = weigh(luma, reference, position, around) {
                blue = blue + weight * borrowed[0];
                red = red + weight * borrowed[1];
                total = total + weight;
            }
            [blue, red, total, unused]
        });
    });
}

pub(super) fn resolve_steady(accumulator: &CpuImage, targets: [&mut CpuImage; 2]) {
    let [cb, cr] = targets;
    CpuImage::render_pair(cb, cr, |y, cb, cr| {
        for ((cb, cr), texel) in cb
            .iter_mut()
            .zip(cr)
            .zip(accumulator.row(y).as_chunks::<CHANNELS>().0)
        {
            (*cb, *cr) = (texel[0] / texel[2], texel[1] / texel[2]);
        }
    });
}
