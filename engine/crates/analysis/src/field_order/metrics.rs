// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Plane, VideoFrame};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FieldMetrics {
    pub a: f64,
    pub b: f64,
    pub intra: f64,
    pub motion: f64,
}

impl FieldMetrics {
    pub(super) fn measure(first: &VideoFrame, second: &VideoFrame) -> Option<Self> {
        let (before, after) = (&first.luma, &second.luma);
        if !same_grid(before, after) {
            return None;
        }
        let top_first = field_grid(before, 0);
        let bottom_first = field_grid(before, 1);
        let top_second = field_grid(after, 0);
        let bottom_second = field_grid(after, 1);
        Some(Self {
            a: difference(&top_first, &bottom_second),
            b: difference(&bottom_first, &top_second),
            intra: (difference(&top_first, &bottom_first)
                + difference(&top_second, &bottom_second))
                / 2.0,
            motion: raw_difference(before, after),
        })
    }

    pub(super) fn is_progressive(&self) -> bool {
        let smallest = self.a.min(self.b);
        let largest = self.a.max(self.b);
        let far_below = self.intra * 4.0 < smallest;
        let balanced = (self.a - self.b).abs() <= largest * 0.2;
        largest > 0.0 && far_below && balanced
    }
}

fn same_grid(first: &Plane, second: &Plane) -> bool {
    let well_formed = |plane: &Plane| {
        plane.width > 0
            && plane.height > 2
            && plane.width.checked_mul(plane.height) == Some(plane.samples.len())
    };
    first.width == second.width
        && first.height == second.height
        && well_formed(first)
        && well_formed(second)
}

fn field_grid(plane: &Plane, parity: usize) -> Vec<f32> {
    let (width, height) = (plane.width, plane.height);
    let field_height = (height - parity).div_ceil(2);
    let mut field = Vec::with_capacity(field_height * width);
    for row in (parity..height).step_by(2) {
        field.extend(plane.row(row).iter().map(|&sample| f32::from(sample)));
    }
    let last = (field_height - 1) as i64;
    let mut grid = vec![0.0_f32; width * height];
    for (row, line) in grid.chunks_exact_mut(width).enumerate() {
        let position = (row as f32 - parity as f32) / 2.0;
        let lower = position.floor() as i64;
        let upper = (lower + 1).clamp(0, last) as usize;
        let clamped_lower = lower.clamp(0, last) as usize;
        let fraction = position - lower as f32;
        let low_row = &field[clamped_lower * width..][..width];
        let high_row = &field[upper * width..][..width];
        for ((out, &low), &high) in line.iter_mut().zip(low_row).zip(high_row) {
            *out = low + (high - low) * fraction;
        }
    }
    grid
}

fn difference(first: &[f32], second: &[f32]) -> f64 {
    if first.len() != second.len() || first.is_empty() {
        return f64::INFINITY;
    }
    let total: f64 = first
        .iter()
        .zip(second)
        .map(|(a, b)| f64::from((a - b).abs()))
        .sum();
    total / first.len() as f64
}

fn raw_difference(first: &Plane, second: &Plane) -> f64 {
    if first.width != second.width || first.height != second.height || first.samples.is_empty() {
        return f64::INFINITY;
    }
    let total: u64 = first
        .samples
        .iter()
        .zip(&second.samples)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    total as f64 / first.samples.len() as f64
}
