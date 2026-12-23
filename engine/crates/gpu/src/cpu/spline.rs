// SPDX-License-Identifier: AGPL-3.0-only

use crate::ScaleParameters;

pub(super) const TAPS: usize = 8;
const FARTHEST: f32 = 1.0e6;

fn spline64(x: f32) -> f32 {
    let x = x.abs();
    if x < 1.0 {
        ((49.0 / 41.0 * x - 6387.0 / 2911.0) * x - 3.0 / 2911.0) * x + 1.0
    } else if x < 2.0 {
        let x = x - 1.0;
        ((-24.0 / 41.0 * x + 4032.0 / 2911.0) * x - 2328.0 / 2911.0) * x
    } else if x < 3.0 {
        let x = x - 2.0;
        ((6.0 / 41.0 * x - 1008.0 / 2911.0) * x + 582.0 / 2911.0) * x
    } else if x < 4.0 {
        let x = x - 3.0;
        ((-1.0 / 41.0 * x + 168.0 / 2911.0) * x - 97.0 / 2911.0) * x
    } else {
        0.0
    }
}

pub(super) struct Kernel {
    pub start: isize,
    pub weights: [f32; TAPS],
    pub total: f32,
}

impl Kernel {
    pub fn at(centre: f32) -> Self {
        let centre = centre.clamp(-FARTHEST, FARTHEST);
        let start = centre.floor() as isize - 3;
        let weights: [f32; TAPS] =
            std::array::from_fn(|tap| spline64((start + tap as isize) as f32 - centre));
        Self {
            start,
            weights,
            total: weights.iter().sum(),
        }
    }

    pub fn along(parameters: ScaleParameters, length: usize) -> Vec<Self> {
        (0..length)
            .map(|index| {
                Self::at((index as f32 + 0.5) * parameters.scale + parameters.offset - 0.5)
            })
            .collect()
    }
}
