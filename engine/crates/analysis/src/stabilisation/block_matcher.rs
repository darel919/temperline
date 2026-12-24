// SPDX-License-Identifier: AGPL-3.0-only

use super::motion_thumbnail::MotionThumbnail;
use super::vector::Vec2;

const BLOCK: usize = 24;
const REACH: usize = 10;
const COLUMNS: usize = 6;
const ROWS: usize = 5;
const MINIMUM_TEXTURE: i64 = 3;
const MARGIN: usize = BLOCK + 2 * REACH;

#[derive(Debug, Clone, Copy)]
pub(super) struct BlockVector {
    pub position: Vec2,
    pub motion: Vec2,
}

pub(super) fn vectors(previous: &MotionThumbnail, current: &MotionThumbnail) -> Vec<BlockVector> {
    let (Some(span_x), Some(span_y)) = (
        previous.width.checked_sub(MARGIN),
        previous.height.checked_sub(MARGIN),
    ) else {
        return Vec::new();
    };
    if previous.width != current.width
        || previous.height != current.height
        || span_x == 0
        || span_y == 0
    {
        return Vec::new();
    }
    let matcher = Matcher {
        previous: &previous.samples,
        current: &current.samples,
        width: previous.width,
    };
    let half = BLOCK as f32 / 2.0;
    let mut found = Vec::new();
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let x = REACH + span_x * column / (COLUMNS - 1);
            let y = REACH + span_y * row / (ROWS - 1);
            let origin = y * previous.width + x;
            if !is_textured(&previous.samples, origin, previous.width) {
                continue;
            }
            if let Some(motion) = matcher.shift(origin) {
                let position = Vec2::new(x as f32 + half, y as f32 + half);
                found.push(BlockVector { position, motion });
            }
        }
    }
    found
}

fn offset(origin: usize, dx: isize, dy: isize, width: usize) -> usize {
    (origin as isize + dy * width as isize + dx) as usize
}

fn is_textured(image: &[u8], origin: usize, width: usize) -> bool {
    let mut total = 0_i64;
    let mut count = 0_i64;
    for y in (0..BLOCK - 2).step_by(2) {
        for x in (0..BLOCK - 2).step_by(2) {
            let index = origin + y * width + x;
            let value = i64::from(image[index]);
            total += (value - i64::from(image[index + 2])).abs()
                + (value - i64::from(image[index + 2 * width])).abs();
            count += 1;
        }
    }
    total >= MINIMUM_TEXTURE * count
}

fn refinement(before: u32, centre: u32, after: u32) -> f32 {
    let curve = i64::from(before) - 2 * i64::from(centre) + i64::from(after);
    if curve <= 0 {
        return 0.0;
    }
    let numerator = (i64::from(before) - i64::from(after)) as f32;
    (numerator / (2 * curve) as f32).clamp(-0.5, 0.5)
}

struct Matcher<'a> {
    previous: &'a [u8],
    current: &'a [u8],
    width: usize,
}

impl Matcher<'_> {
    fn difference(&self, origin: usize, target: usize, step: usize) -> u32 {
        let mut total = 0_u32;
        for y in (0..BLOCK).step_by(step) {
            let first_row = origin + y * self.width;
            let second_row = target + y * self.width;
            for x in (0..BLOCK).step_by(step) {
                total +=
                    u32::from(self.previous[first_row + x].abs_diff(self.current[second_row + x]));
            }
        }
        total
    }

    fn cost(&self, origin: usize, dx: isize, dy: isize, step: usize) -> u32 {
        self.difference(origin, offset(origin, dx, dy, self.width), step)
    }

    fn shift(&self, origin: usize) -> Option<Vec2> {
        let reach = REACH as isize;
        let mut best = (0_isize, 0_isize, self.cost(origin, 0, 0, 2));
        for dy in (-reach..=reach).step_by(2) {
            for dx in (-reach..=reach).step_by(2) {
                let value = self.cost(origin, dx, dy, 2);
                if value < best.2 {
                    best = (dx, dy, value);
                }
            }
        }
        let (coarse_x, coarse_y, _) = best;
        if coarse_x.abs() >= reach || coarse_y.abs() >= reach {
            return None;
        }
        let mut best = (coarse_x, coarse_y, self.cost(origin, coarse_x, coarse_y, 1));
        for dy in coarse_y - 1..=coarse_y + 1 {
            for dx in coarse_x - 1..=coarse_x + 1 {
                let value = self.cost(origin, dx, dy, 1);
                if value < best.2 {
                    best = (dx, dy, value);
                }
            }
        }
        let (x, y, centre) = best;
        if x.abs() >= reach
            || y.abs() >= reach
            || !is_textured(self.current, offset(origin, x, y, self.width), self.width)
        {
            return None;
        }
        let horizontal = refinement(
            self.cost(origin, x - 1, y, 1),
            centre,
            self.cost(origin, x + 1, y, 1),
        );
        let vertical = refinement(
            self.cost(origin, x, y - 1, 1),
            centre,
            self.cost(origin, x, y + 1, 1),
        );
        Some(Vec2::new(x as f32 + horizontal, y as f32 + vertical))
    }
}
