// SPDX-License-Identifier: AGPL-3.0-only

use super::image::CpuImage;
use super::lanes::F4;
use super::sample::{load, smoothstep};
use crate::FusionReference;

const STILL_LOW: f32 = 1.5 / 255.0;
const STILL_HIGH: f32 = 4.0 / 255.0;

pub(super) struct Stillness {
    pub woven: F4,
    pub amount: F4,
}

impl Stillness {
    pub fn of(
        guess: &CpuImage,
        references: &[FusionReference<'_, CpuImage>],
        column: isize,
        row: isize,
    ) -> Self {
        let mut motion = F4::zero();
        let mut woven = F4::zero();
        let (mut nearest, mut opposite, mut same) = (0, 0, 0);
        let (mut low, mut high) = (F4::splat(1.0), F4::zero());
        for reference in references {
            let distance = reference.distance.unsigned_abs();
            if distance % 2 == 1 {
                let value = load(reference.plane.clamped_row(row), column);
                (low, high, opposite) = (low.min(value), high.max(value), opposite + 1);
                if distance == 1 {
                    (woven, nearest) = (woven + value, nearest + 1);
                }
                continue;
            }
            same += 1;
            motion = motion.max(change(guess, reference.plane, column, row));
        }
        if opposite < 2 || same < 1 || nearest < 1 {
            return Self {
                woven: F4::zero(),
                amount: F4::zero(),
            };
        }
        motion = motion.max(high - low);
        Self {
            woven: woven / F4::splat(nearest as f32),
            amount: F4::splat(1.0) - smoothstep(STILL_LOW, STILL_HIGH, motion),
        }
    }
}

fn change(guess: &CpuImage, reference: &CpuImage, column: isize, row: isize) -> F4 {
    let mut largest = F4::zero();
    for dy in [-1, 1] {
        let y = row + dy;
        if y < 0 || y >= guess.height as isize {
            continue;
        }
        let (known, other) = (guess.clamped_row(y), reference.clamped_row(y));
        for dx in -1..=1 {
            largest = largest.max((load(known, column + dx) - load(other, column + dx)).abs());
        }
    }
    largest
}
