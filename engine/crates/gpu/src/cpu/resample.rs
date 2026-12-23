// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::{F4, LANES};
use super::sample::{load, store};
use super::spline::{Kernel, TAPS};
use crate::ScaleParameters;

struct Group {
    start: [isize; LANES],
    weights: [F4; TAPS],
    total: F4,
}

impl Group {
    fn new(kernels: &[Kernel], first: usize, channels: usize) -> Self {
        let last = kernels.len() - 1;
        let pick: [&Kernel; LANES] =
            std::array::from_fn(|lane| &kernels[((first + lane) / channels).min(last)]);
        Self {
            start: pick.map(|kernel| kernel.start),
            weights: std::array::from_fn(|tap| F4::new(pick.map(|kernel| kernel.weights[tap]))),
            total: F4::new(pick.map(|kernel| kernel.total)),
        }
    }

    fn blend(&self, taps: [F4; TAPS]) -> F4 {
        let mut sum = F4::zero();
        for (weight, found) in self.weights.iter().zip(taps) {
            sum = sum + *weight * found;
        }
        sum / self.total
    }

    fn single(&self, line: &[f32]) -> F4 {
        let windows = self.start.map(|start| {
            usize::try_from(start)
                .ok()
                .and_then(|start| line.get(start..))
                .and_then(<[f32]>::first_chunk::<TAPS>)
        });
        let [Some(a), Some(b), Some(c), Some(d)] = windows else {
            return self.clamped(line, 1);
        };
        let half = |from: usize| {
            F4::transpose(
                [a, b, c, d].map(|window| F4::new(std::array::from_fn(|tap| window[from + tap]))),
            )
        };
        let [t0, t1, t2, t3] = half(0);
        let [t4, t5, t6, t7] = half(4);
        self.blend([t0, t1, t2, t3, t4, t5, t6, t7])
    }

    fn clamped(&self, line: &[f32], channels: usize) -> F4 {
        let width = line.len() / channels;
        self.blend(std::array::from_fn(|tap| {
            F4::gather(
                line,
                std::array::from_fn(|lane| {
                    let x = clamp_index(self.start[lane] + tap as isize, width);
                    x * channels + lane % channels
                }),
            )
        }))
    }
}

pub(super) fn resample(source: &CpuImage, parameters: ScaleParameters, target: &mut CpuImage) {
    if parameters.vertical {
        vertically(source, parameters, target);
    } else {
        horizontally(source, parameters, target);
    }
}

fn horizontally(source: &CpuImage, parameters: ScaleParameters, target: &mut CpuImage) {
    let kernels = Kernel::along(parameters, target.width);
    let (stride, channels) = (target.stride(), target.channels);
    let groups: Vec<_> = (0..stride)
        .step_by(LANES)
        .map(|first| Group::new(&kernels, first, channels))
        .collect();
    target.render(|y, out| {
        let line = source.clamped_row(y as isize);
        store(out, |first| {
            let group = &groups[first / LANES];
            if channels == 1 {
                group.single(line)
            } else {
                group.clamped(line, channels)
            }
        });
    });
}

fn vertically(source: &CpuImage, parameters: ScaleParameters, target: &mut CpuImage) {
    let kernels = Kernel::along(parameters, target.height);
    target.render(|y, out| {
        let Some(kernel) = kernels.get(y) else {
            return;
        };
        let lines: [&[f32]; TAPS] =
            std::array::from_fn(|tap| source.clamped_row(kernel.start + tap as isize));
        let weights = kernel.weights.map(F4::splat);
        let total = F4::splat(kernel.total);
        store(out, |x| {
            let mut sum = F4::zero();
            for (weight, line) in weights.iter().zip(lines) {
                sum = sum + *weight * load(line, x as isize);
            }
            sum / total
        });
    });
}
