// SPDX-License-Identifier: AGPL-3.0-only

use super::margins::Margins;
use crate::frame_layout::{at_or_zero, is_well_formed};
use crate::tone::ToneMath;
use crate::vec2::Vec2;
use temperline_model::VideoFrame;

const LEVELS: usize = 256;
const SAMPLE_STEP: usize = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TintTally {
    sum_x: f64,
    sum_y: f64,
    count: usize,
}

impl TintTally {
    pub fn count(&self) -> usize {
        self.count
    }

    pub fn average(&self) -> Vec2 {
        if self.count == 0 {
            return Vec2::ZERO;
        }
        let scale = 255.0 * self.count as f64;
        Vec2::new((self.sum_x / scale) as f32, (self.sum_y / scale) as f32)
    }

    fn add(&mut self, x: f64, y: f64) {
        self.sum_x += x;
        self.sum_y += y;
        self.count += 1;
    }

    fn merge(&mut self, other: &Self) {
        self.sum_x += other.sum_x;
        self.sum_y += other.sum_y;
        self.count += other.count;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameTally {
    pub(super) luma_histogram: Vec<usize>,
    pub(super) gradient_histogram: Vec<usize>,
    pub(super) luma_sum: f64,
    pub(super) clipped: usize,
    pub(super) sampled: usize,
    pub(super) chroma_magnitude: f64,
    pub(super) chroma_count: usize,
    pub(super) shadow: TintTally,
    pub(super) mid: TintTally,
    pub(super) highlight: TintTally,
}

impl Default for FrameTally {
    fn default() -> Self {
        Self {
            luma_histogram: vec![0; LEVELS],
            gradient_histogram: vec![0; LEVELS],
            luma_sum: 0.0,
            clipped: 0,
            sampled: 0,
            chroma_magnitude: 0.0,
            chroma_count: 0,
            shadow: TintTally::default(),
            mid: TintTally::default(),
            highlight: TintTally::default(),
        }
    }
}

impl FrameTally {
    pub fn tally(frame: &VideoFrame, margins: &Margins) -> Self {
        let mut tally = Self::default();
        let luma = &frame.luma;
        let horizontal_inset = margins.left + margins.right + 2;
        let vertical_inset = margins.top + margins.bottom + 2;
        if !is_well_formed(frame) || luma.width <= horizontal_inset || luma.height <= vertical_inset
        {
            return tally;
        }
        let right_edge = luma.width - margins.right;
        for y in (margins.top..luma.height - margins.bottom).step_by(SAMPLE_STEP) {
            for x in (margins.left..right_edge).step_by(SAMPLE_STEP) {
                tally.sample(frame, x, y, right_edge);
            }
        }
        tally
    }

    pub fn merge(&mut self, other: &Self) {
        add_histogram(&mut self.luma_histogram, &other.luma_histogram);
        add_histogram(&mut self.gradient_histogram, &other.gradient_histogram);
        self.luma_sum += other.luma_sum;
        self.clipped += other.clipped;
        self.sampled += other.sampled;
        self.chroma_magnitude += other.chroma_magnitude;
        self.chroma_count += other.chroma_count;
        self.shadow.merge(&other.shadow);
        self.mid.merge(&other.mid);
        self.highlight.merge(&other.highlight);
    }

    fn sample(&mut self, frame: &VideoFrame, x: usize, y: usize, right_edge: usize) {
        let luma = &frame.luma;
        let value = at_or_zero(luma, x, y);
        bump(&mut self.luma_histogram, usize::from(value));
        self.luma_sum += f64::from(value);
        self.sampled += 1;
        if value <= 1 || value >= 254 {
            self.clipped += 1;
        }
        let neighbour_x = if x + 2 < right_edge { x + 2 } else { x };
        let gradient = value.abs_diff(at_or_zero(luma, neighbour_x, y));
        bump(&mut self.gradient_histogram, usize::from(gradient));
        self.sample_chroma(frame, x, y, value);
    }

    fn sample_chroma(&mut self, frame: &VideoFrame, x: usize, y: usize, value: u8) {
        let chroma_x = (x / 2).min(frame.cb.width - 1);
        let chroma_y = (y / 2).min(frame.cb.height - 1);
        let blue = f64::from(at_or_zero(&frame.cb, chroma_x, chroma_y)) - 128.0;
        let red = f64::from(at_or_zero(&frame.cr, chroma_x, chroma_y)) - 128.0;
        let magnitude = (blue * blue + red * red).sqrt();
        self.chroma_magnitude += magnitude;
        self.chroma_count += 1;
        if magnitude < 12.0 && value >= 16 {
            self.tint_band(value).add(blue, red);
        }
    }

    fn tint_band(&mut self, value: u8) -> &mut TintTally {
        let level = ToneMath::displayed(f32::from(value) / 255.0);
        if level < 1.0 / 3.0 {
            &mut self.shadow
        } else if level > 2.0 / 3.0 {
            &mut self.highlight
        } else {
            &mut self.mid
        }
    }
}

fn add_histogram(target: &mut [usize], source: &[usize]) {
    for (slot, count) in target.iter_mut().zip(source) {
        *slot += count;
    }
}

fn bump(histogram: &mut [usize], index: usize) {
    if let Some(slot) = histogram.get_mut(index) {
        *slot += 1;
    }
}
