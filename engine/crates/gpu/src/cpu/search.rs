// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index, mix};
use super::lanes::F4;
use crate::{SearchMode, SearchParameters};

const ROWS: usize = 8;
const COLUMNS: usize = 4;
const SETTLED: f32 = 0.006;
const RING: [[f32; 2]; 4] = [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]];
const SEEDS: [[isize; 2]; 5] = [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]];

type Vector = [f32; 2];

struct Block<'a> {
    reference: &'a CpuImage,
    origin: [isize; 2],
    values: [f32; ROWS * COLUMNS],
}

fn sample_column(row: usize, column: usize) -> isize {
    (column * 4 + 2 * (row & 1)) as isize
}

impl<'a> Block<'a> {
    fn load(current: &CpuImage, reference: &'a CpuImage, origin: [isize; 2]) -> Self {
        let mut values = [0.0; ROWS * COLUMNS];
        for (index, value) in values.iter_mut().enumerate() {
            let (row, column) = (index / COLUMNS, index % COLUMNS);
            *value = current.get(
                origin[0] + sample_column(row, column),
                origin[1] + (row * 2) as isize,
            );
        }
        Self {
            reference,
            origin,
            values,
        }
    }

    fn error(&self, vector: Vector, penalised: f32, limit: f32) -> f32 {
        let whole = [vector[0].floor(), vector[1].floor()];
        let fraction = [vector[0] - whole[0], vector[1] - whole[1]];
        let x = self.origin[0] + whole[0] as isize;
        let y = self.origin[1] + whole[1] as isize;
        let sum = if self.inside(x, y) {
            self.inner_sum(x as usize, y as usize, fraction, |sum| {
                sum / 32.0 + penalised >= limit
            })
        } else {
            self.edge_sum(x, y, fraction)
        };
        sum / 32.0 + penalised
    }

    fn inside(&self, x: isize, y: isize) -> bool {
        x >= 0
            && y >= 0
            && x + 16 <= self.reference.width as isize
            && y + 16 <= self.reference.height as isize
    }

    #[inline(always)]
    fn inner_sum(
        &self,
        x: usize,
        y: usize,
        fraction: Vector,
        hopeless: impl Fn(f32) -> bool,
    ) -> f32 {
        let width = self.reference.width;
        let data = &self.reference.data;
        let (across, down) = (F4::splat(fraction[0]), F4::splat(fraction[1]));
        let pair = |start: usize| match data[start..].first_chunk() {
            Some(window) => {
                let [left, right, _, _] = F4::deinterleave(window);
                [left, right]
            }
            None => [0, 1].map(|next| {
                F4::gather(
                    data,
                    std::array::from_fn(|column| start + column * 4 + next),
                )
            }),
        };
        let mut sum = 0.0;
        for (row, expected) in self.values.as_chunks::<COLUMNS>().0.iter().enumerate() {
            let start = (y + row * 2) * width + x + 2 * (row & 1);
            let [top_left, top_right] = pair(start);
            let [bottom_left, bottom_right] = pair(start + width);
            let upper = top_left.mix(top_right, across);
            let lower = bottom_left.mix(bottom_right, across);
            let errors = (F4::load(expected) - upper.mix(lower, down)).abs();
            for error in errors.array() {
                sum += error;
            }
            if row % 2 == 1 && hopeless(sum) {
                break;
            }
        }
        sum
    }

    fn edge_sum(&self, x: isize, y: isize, fraction: Vector) -> f32 {
        let mut sum = 0.0;
        for (index, value) in self.values.iter().enumerate() {
            let (row, column) = (index / COLUMNS, index % COLUMNS);
            let (x, y) = (x + sample_column(row, column), y + (row * 2) as isize);
            let upper = mix(
                self.reference.get(x, y),
                self.reference.get(x + 1, y),
                fraction[0],
            );
            let lower = mix(
                self.reference.get(x, y + 1),
                self.reference.get(x + 1, y + 1),
                fraction[0],
            );
            sum += (value - mix(upper, lower, fraction[1])).abs();
        }
        sum
    }
}

struct Search<'a> {
    block: Block<'a>,
    predicted: Vector,
    best: Vector,
    error: f32,
    penalty: f32,
}

impl Search<'_> {
    fn consider(&mut self, candidate: Vector) {
        let away = (candidate[0] - self.predicted[0]).hypot(candidate[1] - self.predicted[1]);
        let error = self.block.error(candidate, self.penalty * away, self.error);
        if error < self.error {
            self.error = error;
            self.best = candidate;
        }
    }

    fn seed(&mut self, seeds: &CpuImage, column: usize, row: usize, mode: SearchMode) {
        let descend = mode == SearchMode::Descend;
        let halve = if descend { 2 } else { 1 };
        let scale = halve as f32;
        let base = [(column / halve) as isize, (row / halve) as isize];
        let read = |offset: [isize; 2]| -> Vector {
            let x = clamp_index(base[0] + offset[0], seeds.width);
            let y = clamp_index(base[1] + offset[1], seeds.height);
            std::array::from_fn(|i| seeds.get_channel(x as isize, y as isize, i) * scale)
        };
        self.predicted = read([0, 0]);
        for offset in SEEDS {
            let mut candidate = read(offset);
            if descend {
                candidate = candidate.map(f32::round_ties_even);
            }
            if candidate != self.best {
                self.consider(candidate);
            }
        }
    }

    fn walk(&mut self, parameters: &SearchParameters) {
        let mut step = 1.0;
        let mut previous = self.best;
        let mut stuck = false;
        for iteration in 0..parameters.integer_steps + parameters.fractional_steps {
            if self.error <= SETTLED {
                break;
            }
            if iteration >= parameters.integer_steps {
                step *= 0.5;
            } else if stuck {
                continue;
            }
            let centre = self.best;
            for direction in RING {
                let candidate = [
                    centre[0] + direction[0] * step,
                    centre[1] + direction[1] * step,
                ];
                if candidate != previous {
                    self.consider(candidate);
                }
            }
            stuck = self.best == centre;
            previous = centre;
        }
    }
}

pub(super) fn search_motion(
    current: &CpuImage,
    reference: &CpuImage,
    seeds: Option<&CpuImage>,
    parameters: &SearchParameters,
    vectors: &mut CpuImage,
) {
    vectors.render(|row, out| {
        for (column, texel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let origin = [column as isize * 8 - 4, row as isize * 8 - 4];
            let block = Block::load(current, reference, origin);
            let error = block.error([0.0, 0.0], 0.0, f32::INFINITY);
            let mut search = Search {
                block,
                predicted: [0.0, 0.0],
                best: [0.0, 0.0],
                error,
                penalty: parameters.penalty,
            };
            if let Some(seeds) = seeds.filter(|_| parameters.mode != SearchMode::Coarsest) {
                search.seed(seeds, column, row, parameters.mode);
            }
            search.walk(parameters);
            let [x, y] = search.best;
            let matched = search.block.error(search.best, 0.0, f32::INFINITY);
            texel.copy_from_slice(&[x, y, matched, 0.0]);
        }
    });
}
