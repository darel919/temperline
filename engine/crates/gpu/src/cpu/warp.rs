// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::spline::{Kernel, TAPS};
use crate::WarpParameters;

fn blend<const CHANNELS: usize>(
    source: &CpuImage,
    across: &Kernel,
    down: &Kernel,
) -> [f32; CHANNELS] {
    let mut sum = [0.0f32; CHANNELS];
    let mut total = 0.0;
    let (texels, _) = source.data.as_chunks::<CHANNELS>();
    let inside = usize::try_from(across.start)
        .ok()
        .filter(|start| start + TAPS <= source.width);
    for (row, vertical) in down.weights.iter().enumerate() {
        let start = clamp_index(down.start + row as isize, source.height) * source.width;
        let line = &texels[start..start + source.width];
        let found: [[f32; CHANNELS]; TAPS] = match inside.and_then(|x| line[x..].first_chunk()) {
            Some(window) => *window,
            None => std::array::from_fn(|tap| {
                line[clamp_index(across.start + tap as isize, source.width)]
            }),
        };
        for (horizontal, texel) in across.weights.iter().zip(found) {
            let weight = vertical * horizontal;
            for (value, found) in sum.iter_mut().zip(texel) {
                *value += weight * found;
            }
            total += weight;
        }
    }
    sum.map(|value| value / total)
}

fn warp_channels<const CHANNELS: usize>(
    source: &CpuImage,
    parameters: &WarpParameters,
    target: &mut CpuImage,
) {
    let WarpParameters {
        column_x,
        column_y,
        offset,
        chroma,
    } = *parameters;
    target.render(|y, out| {
        for (x, texel) in out.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let output = if chroma {
                [x * 2.0 - 0.5, y * 2.0]
            } else {
                [x, y]
            };
            let centre: [f32; 2] = std::array::from_fn(|i| {
                column_x[i] * output[0] + column_y[i] * output[1] + offset[i] - 0.5
            });
            *texel = blend(source, &Kernel::at(centre[0]), &Kernel::at(centre[1]));
        }
    });
}

pub(super) fn warp(source: &CpuImage, parameters: &WarpParameters, target: &mut CpuImage) {
    match target.channels {
        1 => warp_channels::<1>(source, parameters, target),
        2 => warp_channels::<2>(source, parameters, target),
        _ => warp_channels::<4>(source, parameters, target),
    }
}
