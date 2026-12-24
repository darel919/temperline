// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, mix};
use super::pointwise::{
    StillnessCounts, bilinear, comb_free, motion_texel, realness_at, smooth_step, stillness_counts,
};
use crate::{FusionInput, FusionParameters, FusionReference};

const STILL_LOW: f32 = 1.5 / 255.0;
const STILL_HIGH: f32 = 4.0 / 255.0;

struct Pixel<'a, 'b> {
    inputs: &'a [FusionInput<'b, CpuImage>; 2],
    parameters: &'a FusionParameters,
    x: isize,
    y: isize,
}

struct Gathered {
    above: [f32; 2],
    below: [f32; 2],
    spatial: [f32; 2],
    sum: [f32; 2],
    total: [f32; 2],
    woven: [f32; 2],
    motion: [f32; 2],
    low: [f32; 2],
    high: [f32; 2],
}

impl Pixel<'_, '_> {
    fn gathered(&self) -> Gathered {
        let [first, second] = self.inputs;
        let line = |dy: isize| [first, second].map(|input| input.guess.get(self.x, self.y + dy));
        Gathered {
            above: line(-1),
            below: line(1),
            spatial: line(0),
            sum: [0.0; 2],
            total: [self.parameters.spatial_weight; 2],
            woven: [0.0; 2],
            motion: [0.0; 2],
            low: [1.0; 2],
            high: [0.0; 2],
        }
    }

    fn observe(&self, planes: [&CpuImage; 2], distance: u32, found: &mut Gathered) {
        let height = self.inputs[0].guess.height as isize;
        for (plane, image) in planes.into_iter().enumerate() {
            if distance % 2 == 1 {
                let value = image.get(self.x, self.y);
                found.low[plane] = found.low[plane].min(value);
                found.high[plane] = found.high[plane].max(value);
                if distance == 1 {
                    found.woven[plane] += value;
                }
                continue;
            }
            for (near, line) in [(-1, found.above), (1, found.below)] {
                if (0..height).contains(&(self.y + near)) {
                    let apart = (line[plane] - image.get(self.x, self.y + near)).abs();
                    found.motion[plane] = found.motion[plane].max(apart);
                }
            }
        }
    }

    fn borrow(
        &self,
        planes: [&CpuImage; 2],
        reference: &FusionReference<'_, CpuImage>,
        found: &mut Gathered,
    ) {
        let centre = [self.x as f32 + 0.5, self.y as f32 + 0.5];
        let block = centre.map(|value| {
            ((value * self.parameters.plane_scale - 4.0) / 8.0 + 0.5).floor() as isize
        });
        let [right, down, error] = motion_texel(reference.vectors, block[0], block[1]);
        let shift = [right, down].map(|value| value / self.parameters.plane_scale);
        let matched = error / self.parameters.block_sigma;
        let share = realness_at(self.y as f32 + shift[1], reference.parity)
            * reference.weight
            * (-matched * matched).exp();
        if share <= 0.0 {
            return;
        }
        let at = [centre[0] + shift[0], centre[1] + shift[1]];
        for (plane, image) in planes.into_iter().enumerate() {
            let apart = (found.above[plane] - bilinear(image, at[0], at[1] - 1.0)).abs()
                + (found.below[plane] - bilinear(image, at[0], at[1] + 1.0)).abs();
            let error = apart * 0.5 / self.parameters.local_sigma;
            let weight = share * (-error * error).exp();
            found.sum[plane] += weight * (bilinear(image, at[0], at[1]) - found.spatial[plane]);
            found.total[plane] += weight;
        }
    }

    fn resolve(&self, counts: &StillnessCounts, found: &Gathered) -> [f32; 2] {
        let height = self.inputs[0].guess.height as isize;
        std::array::from_fn(|plane| {
            let (woven, still) = if counts.decides() {
                let moved = found.motion[plane].max(found.high[plane] - found.low[plane]);
                let still = 1.0 - smooth_step(STILL_LOW, STILL_HIGH, moved);
                (found.woven[plane] / counts.nearest as f32, still)
            } else {
                (0.0, 0.0)
            };
            let spatial = found.spatial[plane];
            let value = mix(
                spatial + found.sum[plane] / found.total[plane],
                woven,
                still,
            );
            if self.y <= 0 || self.y >= height - 1 {
                return value;
            }
            let around = [found.above[plane], found.below[plane]];
            let threshold = self.parameters.comb_threshold;
            comb_free(value, around, spatial, still, threshold)
        })
    }

    fn fuse(&self, counts: &StillnessCounts) -> [f32; 2] {
        let [first, second] = self.inputs;
        let mut found = self.gathered();
        for (reference, other) in first.references.iter().zip(second.references) {
            let planes = [reference.plane, other.plane];
            self.observe(planes, reference.distance.unsigned_abs(), &mut found);
            self.borrow(planes, reference, &mut found);
        }
        self.resolve(counts, &found)
    }
}

pub(super) fn fuse(
    inputs: &[FusionInput<'_, CpuImage>; 2],
    parameters: &FusionParameters,
    targets: [&mut CpuImage; 2],
) {
    let [first, second] = targets;
    let [cb, cr] = inputs;
    let counts = stillness_counts(cb.references);
    CpuImage::render_pair(first, second, |y, one, two| {
        if y % 2 == parameters.parity {
            one.copy_from_slice(cb.guess.row(y));
            two.copy_from_slice(cr.guess.row(y));
            return;
        }
        for (x, (one, two)) in one.iter_mut().zip(two).enumerate() {
            let pixel = Pixel {
                inputs,
                parameters,
                x: x as isize,
                y: y as isize,
            };
            [*one, *two] = pixel.fuse(&counts);
        }
    });
}
