// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Plane;

use super::vector::Vec2;

pub(super) const REDUCTION: usize = 4;

#[derive(Debug, Clone)]
pub(super) struct MotionThumbnail {
    pub width: usize,
    pub height: usize,
    pub origin: Vec2,
    pub samples: Vec<u8>,
    pub source: Vec2,
}

impl MotionThumbnail {
    pub(super) fn new(luma: &Plane, parity: Option<usize>) -> Self {
        let source = Vec2::new(luma.width as f32, luma.height as f32);
        let columns = luma.width / REDUCTION;
        let rows = luma.height / REDUCTION;
        let (width, height, samples) =
            if luma.width.checked_mul(luma.height) == Some(luma.samples.len()) {
                (columns, rows, reduce(luma, parity, columns, rows))
            } else {
                (0, 0, Vec::new())
            };
        let centre = (REDUCTION - 1) as f32 / 2.0;
        let origin = Vec2::new(centre, parity.map_or(centre, |field| (field + 1) as f32));
        Self {
            width,
            height,
            origin,
            samples,
            source,
        }
    }
}

fn reduce(luma: &Plane, parity: Option<usize>, columns: usize, rows: usize) -> Vec<u8> {
    let start = parity.unwrap_or(0);
    let line_step = if parity.is_some() { 2 } else { 1 };
    let lines = REDUCTION / line_step;
    let area = lines * REDUCTION;
    let mut reduced = vec![0_u8; columns * rows];
    for row in 0..rows {
        for column in 0..columns {
            let mut sum = 0_usize;
            for line in 0..lines {
                let origin =
                    (row * REDUCTION + start + line * line_step) * luma.width + column * REDUCTION;
                sum += luma.samples[origin..origin + REDUCTION]
                    .iter()
                    .map(|&sample| usize::from(sample))
                    .sum::<usize>();
            }
            reduced[row * columns + column] = (sum / area) as u8;
        }
    }
    reduced
}
