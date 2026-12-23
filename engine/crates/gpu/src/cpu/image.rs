// SPDX-License-Identifier: AGPL-3.0-only

use super::threads::{for_row_pairs, for_rows};
use crate::Channels;

pub struct CpuImage {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) channels: usize,
    pub(super) data: Vec<f32>,
}

impl CpuImage {
    pub(super) fn new(width: usize, height: usize, channels: Channels) -> Self {
        let channels = channels.count();
        Self {
            width,
            height,
            channels,
            data: vec![0.0; width * height * channels],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub(super) fn stride(&self) -> usize {
        self.width * self.channels
    }

    pub(super) fn row(&self, y: usize) -> &[f32] {
        let start = y * self.stride();
        &self.data[start..start + self.stride()]
    }

    pub(super) fn clamped_row(&self, y: isize) -> &[f32] {
        self.row(clamp_index(y, self.height))
    }

    #[inline]
    pub(super) fn get(&self, x: isize, y: isize) -> f32 {
        self.get_channel(x, y, 0)
    }

    #[inline]
    pub(super) fn get_channel(&self, x: isize, y: isize, channel: usize) -> f32 {
        let (x, y) = (clamp_index(x, self.width), clamp_index(y, self.height));
        self.data[(y * self.width + x) * self.channels + channel]
    }

    pub(super) fn render_unrounded(&mut self, work: impl Fn(usize, &mut [f32]) + Sync) {
        let stride = self.stride();
        for_rows(&mut self.data, stride, work);
    }

    pub(super) fn render(&mut self, work: impl Fn(usize, &mut [f32]) + Sync) {
        let stride = self.stride();
        for_rows(&mut self.data, stride, |y, row| {
            work(y, row);
            halve(row);
        });
    }

    pub(super) fn render_pair(
        first: &mut Self,
        second: &mut Self,
        work: impl Fn(usize, &mut [f32], &mut [f32]) + Sync,
    ) {
        let strides = (first.stride(), second.stride());
        let rows = (first.data.as_mut_slice(), strides.0);
        let others = (second.data.as_mut_slice(), strides.1);
        for_row_pairs(rows, others, |y, first, second| {
            work(y, first, second);
            halve(first);
            halve(second);
        });
    }
}

fn halve(row: &mut [f32]) {
    for value in row {
        *value = f32::from_bits(value.to_bits() & !0x1fff);
    }
}

#[inline(always)]
pub(super) fn clamp_index(index: isize, length: usize) -> usize {
    index.clamp(0, length as isize - 1) as usize
}

pub(super) fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}
