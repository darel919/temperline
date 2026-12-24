// SPDX-License-Identifier: AGPL-3.0-only

use super::image::CpuImage;
use super::lanes::F4;
use super::motion_at::motion_at;
use super::sample::{gaussian, load, sample_at, store};
use crate::{SteadyLumaParameters, SteadyReference};

const PATCH: [[f32; 2]; 4] = [[-1.0, -0.5], [0.5, -1.0], [1.0, 0.5], [-0.5, 1.0]];

fn patch(image: &CpuImage, x: F4, y: F4) -> [F4; 4] {
    PATCH.map(|[across, down]| sample_at(image, x + F4::splat(across), y + F4::splat(down)))
}

fn squared(value: F4, sigma: f32) -> F4 {
    let ratio = value / F4::splat(sigma);
    ratio * ratio
}

fn steadied(
    luma: &CpuImage,
    references: &[SteadyReference<'_, CpuImage>],
    parameters: &SteadyLumaParameters,
    [column, row]: [usize; 2],
) -> F4 {
    let x = F4::counting(column) + F4::splat(0.5);
    let y = F4::splat(row as f32 + 0.5);
    let centre = load(luma.row(row), column as isize);
    let around = patch(luma, x, y);
    let mut sum = centre;
    let mut total = F4::splat(1.0);
    for reference in references {
        let plane = reference.planes[0];
        let [across, down, error] = motion_at(reference.vectors, x, y);
        let (x, y) = (x + across, y + down);
        let shape = patch(plane, x, y)
            .into_iter()
            .zip(around)
            .fold(F4::zero(), |sum, (found, own)| sum + (found - own).abs())
            * F4::splat(0.25);
        let value = sample_at(plane, x, y);
        let distance = squared(shape, parameters.patch_sigma)
            + squared(value - centre, parameters.point_sigma)
            + squared(error, parameters.block_sigma);
        let weight = F4::splat(reference.weight) * gaussian(F4::zero() - distance);
        sum = sum + weight * value;
        total = total + weight;
    }
    sum / total
}

pub(super) fn steady_luma(
    luma: &CpuImage,
    references: &[SteadyReference<'_, CpuImage>],
    parameters: &SteadyLumaParameters,
    target: &mut CpuImage,
) {
    target.render(|y, row| store(row, |x| steadied(luma, references, parameters, [x, y])));
}
