// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::{F4, LANES};
use super::sample::{Axis, load, realness, sample, sample_at, smoothstep, store_texels};
use super::stillness::Stillness;
use crate::{FusionParameters, FusionReference};

const CHANNELS: usize = 4;

type References<'a, 'b> = &'a [FusionReference<'b, CpuImage>];

struct Block {
    column: [isize; LANES],
    row: isize,
    across: F4,
    down: f32,
}

#[derive(Default)]
struct Closeness {
    known: Option<([f32; LANES], [f32; LANES])>,
}

impl Closeness {
    #[inline(always)]
    fn of(&mut self, exponent: F4, shares: [f32; LANES]) -> F4 {
        let exponent = exponent.array();
        let mut found = [0.0; LANES];
        for lane in 0..LANES {
            if shares[lane] == 0.0 {
                continue;
            }
            found[lane] = match self.known {
                Some((before, result)) if before[lane] == exponent[lane] => result[lane],
                _ if lane > 0
                    && shares[lane - 1] != 0.0
                    && exponent[lane - 1] == exponent[lane] =>
                {
                    found[lane - 1]
                }
                _ => exponent[lane].exp(),
            };
        }
        let computed = std::array::from_fn(|lane| {
            if shares[lane] == 0.0 {
                f32::NAN
            } else {
                exponent[lane]
            }
        });
        self.known = Some((computed, found));
        F4::new(found)
    }
}

struct Group<'a> {
    guess: &'a CpuImage,
    parameters: &'a FusionParameters,
    column: isize,
    row: isize,
    centre: [F4; 2],
    block: Block,
    central: [[isize; LANES]; 2],
}

impl<'a> Group<'a> {
    fn new(guess: &'a CpuImage, parameters: &'a FusionParameters, x: usize, y: usize) -> Self {
        let scale = F4::splat(parameters.plane_scale);
        let centre = [F4::counting(x) + F4::splat(0.5), F4::splat(y as f32 + 0.5)];
        let block = centre.map(|value| (value * scale - F4::splat(4.0)) / F4::splat(8.0));
        let first = block.map(F4::floor);
        let index = |value: F4| value.array().map(|value| value as isize);
        Self {
            guess,
            parameters,
            column: x as isize,
            row: y as isize,
            centre,
            block: Block {
                column: index(first[0]),
                row: index(first[1])[0],
                across: block[0] - first[0],
                down: (block[1] - first[1]).array()[0],
            },
            central: block.map(|value| index((value + F4::splat(0.5)).floor())),
        }
    }

    #[inline(always)]
    fn vectors(&self, field: &CpuImage, column: [isize; LANES], row: isize) -> [F4; 3] {
        let start = clamp_index(row, field.height) * field.width;
        let (texels, _) = field.data.as_chunks::<CHANNELS>();
        let texel = |column: isize| &texels[start + clamp_index(column, field.width)];
        let [x, y, error, _] = if column[0] == column[LANES - 1] {
            texel(column[0]).map(F4::splat)
        } else {
            F4::transpose(column.map(|column| F4::load(texel(column))))
        };
        let scale = F4::splat(self.parameters.plane_scale);
        [x / scale, y / scale, error]
    }

    #[inline(always)]
    fn local_error(&self, reference: &FusionReference<'_, CpuImage>) -> F4 {
        let field = reference.vectors;
        let [right, down, _] = self.vectors(field, self.central[0], self.central[1][0]);
        let shift = [right, down];
        let rows = [-1isize, 1].map(|dy| {
            let y = self.centre[1] + F4::splat(dy as f32) + shift[1];
            let line = self.guess.clamped_row(self.row + dy);
            (line, Axis::new(y, reference.plane.height))
        });
        let mut total = F4::zero();
        for dx in -1..=1 {
            let x = self.centre[0] + F4::splat(dx as f32) + shift[0];
            let across = Axis::new(x, reference.plane.width);
            for (line, down) in &rows {
                let known = load(line, self.column + dx);
                total = total + (known - sample(reference.plane, &across, down)).abs();
            }
        }
        total / F4::splat(6.0) / F4::splat(self.parameters.local_sigma)
    }

    #[inline(always)]
    fn accumulate(&self, reference: &FusionReference<'_, CpuImage>, sum: &mut F4, weight: &mut F4) {
        let field = reference.vectors;
        let mut local = None;
        let mut closeness = Closeness::default();
        let mut fetched: Option<([[f32; LANES]; 2], F4)> = None;
        for corner in 0..4 {
            let (dx, dy) = (corner & 1, corner >> 1);
            let across = if dx == 1 {
                self.block.across
            } else {
                F4::splat(1.0) - self.block.across
            };
            let down = F4::splat(if dy == 1 {
                self.block.down
            } else {
                1.0 - self.block.down
            });
            let column = self.block.column.map(|column| column + dx);
            let row = self.block.row + dy;
            let [right, lower, error] = self.vectors(field, column, row);
            let shift = [right, lower];
            let real = realness(self.centre[1] - F4::splat(0.5) + shift[1], reference.parity);
            let share = across * down * real * F4::splat(reference.weight);
            let shares = share.array();
            if shares == [0.0; LANES] {
                continue;
            }
            let local = *local.get_or_insert_with(|| self.local_error(reference));
            let matched = error / F4::splat(self.parameters.block_sigma);
            let exponent = (F4::zero() - matched) * matched - local * local;
            let close = closeness.of(exponent, shares);
            let value = across * down * close * real * F4::splat(reference.weight);
            let moved = shift.map(F4::array);
            let found = match fetched {
                Some((previous, found)) if previous == moved => found,
                _ => sample_at(
                    reference.plane,
                    self.centre[0] + shift[0],
                    self.centre[1] + shift[1],
                ),
            };
            fetched = Some((moved, found));
            *sum = *sum + value * found;
            *weight = *weight + value;
        }
    }

    fn fuse(&self, spatial: F4, references: References<'_, '_>) -> [F4; 2] {
        let mut sum = spatial * F4::splat(self.parameters.spatial_weight);
        let mut weight = F4::splat(self.parameters.spatial_weight);
        for reference in references {
            self.accumulate(reference, &mut sum, &mut weight);
        }
        let still = Stillness::of(self.guess, references, self.column, self.row);
        [(sum / weight).mix(still.woven, still.amount), still.amount]
    }
}

pub(super) fn fuse(
    guess: &CpuImage,
    references: References<'_, '_>,
    parameters: &FusionParameters,
    target: &mut CpuImage,
) {
    target.render(|y, out| {
        let line = guess.row(y);
        store_texels(out, |x| {
            let spatial = load(line, x as isize);
            if y % 2 == parameters.parity {
                return [spatial, spatial];
            }
            Group::new(guess, parameters, x, y).fuse(spatial, references)
        });
    });
}

pub(super) fn comb_check(
    fused: &CpuImage,
    guess: &CpuImage,
    parity: usize,
    threshold: f32,
    target: &mut CpuImage,
) {
    let (width, height) = (target.width, target.height);
    target.render(|y, out| {
        let checked = y % 2 != parity && y > 0 && y + 1 < height;
        let channel = |line: &[f32], x: usize, channel: usize| {
            F4::gather(
                line,
                std::array::from_fn(|lane| (x + lane).min(width - 1) * 2 + channel),
            )
        };
        super::sample::store(out, |x| {
            let value = channel(fused.row(y), x, 0);
            if !checked {
                return value;
            }
            let above = channel(fused.row(y - 1), x, 0);
            let below = channel(fused.row(y + 1), x, 0);
            let excess = (value - above.max(below)).max(above.min(below) - value);
            let combed = smoothstep(threshold, threshold * 2.0, excess);
            let spatial = load(guess.row(y), x as isize);
            let differs = smoothstep(0.02, 0.08, (value - spatial).abs());
            let moving = F4::splat(1.0) - channel(fused.row(y), x, 1);
            value.mix(spatial, combed * differs * moving)
        });
    });
}
