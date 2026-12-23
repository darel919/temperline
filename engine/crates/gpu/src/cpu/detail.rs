// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::F4;
use super::sample::{gaussian, load, store, store_texels};

const AGREEMENT: f32 = 8.0 / 255.0;
const OUTLIER_TOLERANCE: f32 = 2.5;
const OVERSHOOT: f32 = 0.1;

fn channel(line: &[f32], start: isize, channel: usize) -> F4 {
    let width = line.len() / 2;
    F4::gather(
        line,
        std::array::from_fn(|lane| clamp_index(start + lane as isize, width) * 2 + channel),
    )
}

pub(super) fn detail_trust(residual: &CpuImage, trusted: &mut CpuImage) {
    trusted.render(|y, out| {
        let y = y as isize;
        let (above, line, below) = (
            residual.clamped_row(y - 1),
            residual.clamped_row(y),
            residual.clamped_row(y + 1),
        );
        store_texels(out, |x| {
            let x = x as isize;
            let own = channel(line, x, 0);
            let around = own
                + channel(line, x - 1, 0)
                + channel(line, x + 1, 0)
                + channel(above, x, 0)
                + channel(below, x, 0);
            let mismatch = around / F4::splat(5.0) / F4::splat(AGREEMENT);
            let outlier = own / F4::splat(AGREEMENT * OUTLIER_TOLERANCE);
            let trust = gaussian((F4::zero() - mismatch) * mismatch - outlier * outlier);
            [own, channel(line, x, 1) * trust]
        });
    });
}

pub(super) fn detail_range(initial: &CpuImage, range: &mut CpuImage) {
    range.render(|y, out| {
        let line = initial.row(y);
        store_texels(out, |x| {
            let (mut low, mut high) = (F4::splat(1.0), F4::zero());
            for column in -2..=2 {
                let value = load(line, x as isize + column);
                (low, high) = (low.min(value), high.max(value));
            }
            [low, high]
        });
    });
}

pub(super) fn detail_limit(estimate: &CpuImage, range: &CpuImage, target: &mut CpuImage) {
    target.render(|y, out| {
        let lines: [&[f32]; 5] =
            std::array::from_fn(|row| range.clamped_row(y as isize + row as isize - 2));
        let known = estimate.row(y);
        store(out, |x| {
            let (mut low, mut high) = (F4::splat(1.0), F4::zero());
            for line in lines {
                low = low.min(channel(line, x as isize, 0));
                high = high.max(channel(line, x as isize, 1));
            }
            let slack = (high - low) * F4::splat(OVERSHOOT);
            load(known, x as isize).max(low - slack).min(high + slack)
        });
    });
}
