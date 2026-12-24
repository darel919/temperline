// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, mix};
use super::pointwise::{
    bilinear, comb_free, motion_texel, realness_at, smooth_step, stillness_counts,
};
use crate::{FusionParameters, FusionReference};

const CELL: usize = 8;
const APRON: isize = 4;
const STILL_LOW: f32 = 1.5 / 255.0;
const STILL_HIGH: f32 = 4.0 / 255.0;
const SLOTS: usize = 6;
const LEVEL_SHARE: f32 = 0.25;

type Row = [f32; CELL];
type References<'a, 'b> = &'a [FusionReference<'b, CpuImage>];

struct Sums {
    value: Row,
    weight: Row,
}

#[derive(Clone, Copy)]
struct Corner {
    shift: [f32; 2],
    weight: f32,
}

struct Line<'a> {
    guess: &'a CpuImage,
    references: References<'a, 'a>,
    parameters: &'a FusionParameters,
    y: isize,
    cell_row: isize,
    blend_down: f32,
}

impl Line<'_> {
    fn corners(&self, reference: &FusionReference<'_, CpuImage>, cell: isize) -> [Corner; 4] {
        let missing = 1 - self.parameters.parity;
        std::array::from_fn(|corner| {
            let column = cell + (corner & 1) as isize;
            let row = self.cell_row + (corner >> 1) as isize;
            let [x, y, error] = motion_texel(reference.vectors, column, row);
            let matched = error / self.parameters.block_sigma;
            let real = realness_at(missing as f32 + y, reference.parity);
            Corner {
                shift: [x, y],
                weight: real * reference.weight * (-matched * matched).exp(),
            }
        })
    }

    fn still(&self, left: isize) -> Option<(Row, Row)> {
        let counts = stillness_counts(self.references);
        if !counts.decides() {
            return None;
        }
        let (mut woven, mut motion) = ([0.0; CELL], [0.0; CELL]);
        for (lane, x) in (left..left + CELL as isize).enumerate() {
            (woven[lane], motion[lane]) = self.opposite_fields(x);
            woven[lane] /= counts.nearest as f32;
        }
        let mut still = [0.0; CELL];
        if motion.iter().all(|&found| found >= STILL_HIGH) {
            return Some((woven, still));
        }
        for (lane, x) in (left..left + CELL as isize).enumerate() {
            motion[lane] = motion[lane].max(self.same_fields(x));
        }
        for (lane, found) in still.iter_mut().enumerate() {
            let [before, after] = [lane.saturating_sub(1), (lane + 1).min(CELL - 1)];
            let around = motion[before].max(motion[lane]).max(motion[after]);
            *found = 1.0 - smooth_step(STILL_LOW, STILL_HIGH, around);
        }
        Some((woven, still))
    }

    fn opposite_fields(&self, x: isize) -> (f32, f32) {
        let (mut nearest, mut low, mut high) = (0.0, 1.0f32, 0.0f32);
        for reference in self.references {
            let distance = reference.distance.unsigned_abs();
            if distance % 2 == 0 {
                continue;
            }
            let value = reference.plane.get(x, self.y);
            (low, high) = (low.min(value), high.max(value));
            if distance == 1 {
                nearest += value;
            }
        }
        (nearest, high - low)
    }

    fn same_fields(&self, x: isize) -> f32 {
        let height = self.guess.height as isize;
        let lines = [self.y - 1, self.y + 1]
            .into_iter()
            .filter(|y| (0..height).contains(y));
        lines
            .flat_map(|y| {
                self.references
                    .iter()
                    .filter(|reference| reference.distance % 2 == 0)
                    .map(move |reference| (self.guess.get(x, y) - reference.plane.get(x, y)).abs())
            })
            .fold(0.0, f32::max)
    }

    fn trust(
        &self,
        reference: &FusionReference<'_, CpuImage>,
        left: isize,
        shift: [f32; 2],
    ) -> [Row; 2] {
        let mut level = [0.0; CELL];
        let apart: Row = std::array::from_fn(|lane| {
            let x = left + lane as isize;
            let at = [x as f32 + 0.5 + shift[0], self.y as f32 + 0.5 + shift[1]];
            let above =
                self.guess.get(x, self.y - 1) - bilinear(reference.plane, at[0], at[1] - 1.0);
            let below =
                self.guess.get(x, self.y + 1) - bilinear(reference.plane, at[0], at[1] + 1.0);
            level[lane] = -LEVEL_SHARE * (above + below);
            above.abs() + below.abs()
        });
        let trusted = std::array::from_fn(|lane| {
            let around =
                apart[lane.saturating_sub(1)] + apart[lane] + apart[(lane + 1).min(CELL - 1)];
            let error = around / 6.0 / self.parameters.local_sigma;
            (-error * error).exp()
        });
        [trusted, level]
    }

    fn blend(
        &self,
        reference: &FusionReference<'_, CpuImage>,
        corners: &[Corner; 4],
        left: isize,
        spatial: &Row,
        sums: &mut Sums,
    ) {
        if corners.iter().all(|corner| corner.weight <= 0.0) {
            return;
        }
        let uniform = corners
            .iter()
            .all(|corner| corner.shift == corners[0].shift);
        let down = self.blend_down;
        let row = usize::from(down >= 0.5) * 2;
        let trusts = [row, row + 1].map(|near| self.trust(reference, left, corners[near].shift));
        for lane in 0..CELL {
            let x = (left + lane as isize) as f32 + 0.5;
            let across = (lane as f32 + 0.5) / CELL as f32;
            let [trusted, level] = &trusts[usize::from(across >= 0.5)];
            let (trust, expected) = (trusted[lane], spatial[lane] + level[lane]);
            let mut add = |weight: f32, shift: [f32; 2]| {
                let at = [x + shift[0], self.y as f32 + 0.5 + shift[1]];
                let value = bilinear(reference.plane, at[0], at[1]);
                sums.value[lane] += weight * (value - expected);
                sums.weight[lane] += weight;
            };
            if uniform {
                let top = mix(corners[0].weight, corners[1].weight, across);
                let bottom = mix(corners[2].weight, corners[3].weight, across);
                add(mix(top, bottom, down) * trust, corners[0].shift);
                continue;
            }
            for (index, corner) in corners.iter().enumerate() {
                if corner.weight <= 0.0 {
                    continue;
                }
                let along = if index & 1 == 1 { across } else { 1.0 - across };
                let beside = if index >> 1 == 1 { down } else { 1.0 - down };
                add(along * beside * corner.weight * trust, corner.shift);
            }
        }
    }

    fn finish(&self, x: isize, spatial: f32, blended: f32, [woven, still]: [f32; 2]) -> f32 {
        let value = mix(blended, woven, still);
        if self.y <= 0 || self.y >= self.guess.height as isize - 1 {
            return value;
        }
        comb_free(
            value,
            [self.guess.get(x, self.y - 1), self.guess.get(x, self.y + 1)],
            spatial,
            still,
            self.parameters.comb_threshold,
        )
    }

    fn fuse(&self, group: usize, out: &mut [f32]) {
        let left = (group * CELL) as isize - APRON;
        let cell = group as isize - 1;
        let still = self.still(left);
        let spatial: Row = std::array::from_fn(|lane| self.guess.get(left + lane as isize, self.y));
        let mut sums = Sums {
            value: [0.0; CELL],
            weight: [self.parameters.spatial_weight; CELL],
        };
        for reference in self.references {
            let corners = self.corners(reference, cell);
            self.blend(reference, &corners, left, &spatial, &mut sums);
        }
        for lane in 0..CELL {
            let x = left + lane as isize;
            let Some(target) = usize::try_from(x).ok().and_then(|x| out.get_mut(x)) else {
                continue;
            };
            let settled = still.map_or([0.0; 2], |(woven, still)| [woven[lane], still[lane]]);
            let blended = spatial[lane] + sums.value[lane] / sums.weight[lane];
            *target = self.finish(x, spatial[lane], blended, settled);
        }
    }
}

pub(super) fn fuse(
    guess: &CpuImage,
    references: References<'_, '_>,
    parameters: &FusionParameters,
    target: &mut CpuImage,
) {
    let missing = 1 - parameters.parity;
    let references = &references[..references.len().min(SLOTS)];
    target.render(|y, out| {
        if y % 2 == parameters.parity {
            out.copy_from_slice(guess.row(y));
            return;
        }
        let shifted = y - missing + APRON as usize;
        let line = Line {
            guess,
            references,
            parameters,
            y: y as isize,
            cell_row: (shifted / CELL) as isize - 1,
            blend_down: ((shifted % CELL) as f32 + missing as f32 + 0.5) / CELL as f32,
        };
        for group in 0..(guess.width + APRON as usize).div_ceil(CELL) {
            line.fuse(group, out);
        }
    });
}
