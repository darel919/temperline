// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::Range;

use crate::frame_layout::{at_or_zero, is_well_formed};
use temperline_model::VideoFrame;

const HISTOGRAM_BINS: usize = 16;
const SIGNATURE_LEN: usize = HISTOGRAM_BINS + 2;
const SAMPLE_STEP: usize = 4;

type Signature = [f64; SIGNATURE_LEN];

pub struct SceneCutDetector;

impl SceneCutDetector {
    pub const DEFAULT_THRESHOLD: f64 = 0.35;

    pub fn shots(frames: &[VideoFrame], threshold: f64) -> Vec<Range<usize>> {
        let Some(first) = frames.first() else {
            return Vec::new();
        };
        let mut ranges = Vec::new();
        let mut start = 0;
        let mut previous = signature(first);
        for (index, frame) in frames.iter().enumerate().skip(1) {
            let current = signature(frame);
            if distance(&previous, &current) > threshold {
                ranges.push(start..index);
                start = index;
            }
            previous = current;
        }
        ranges.push(start..frames.len());
        ranges
    }
}

fn signature(frame: &VideoFrame) -> Signature {
    let mut bins: Signature = [0.0; SIGNATURE_LEN];
    let chroma_ready = is_well_formed(frame);
    let luma = &frame.luma;
    let mut count = 0usize;
    for y in (0..luma.height).step_by(SAMPLE_STEP) {
        for x in (0..luma.width).step_by(SAMPLE_STEP) {
            let value = at_or_zero(luma, x, y);
            let bin = (usize::from(value) / 16).min(HISTOGRAM_BINS - 1);
            bins[bin] += 1.0;
            if chroma_ready {
                let chroma_x = (x / 2).min(frame.cb.width - 1);
                let chroma_y = (y / 2).min(frame.cb.height - 1);
                bins[HISTOGRAM_BINS] +=
                    f64::from(at_or_zero(&frame.cb, chroma_x, chroma_y)) - 128.0;
                bins[HISTOGRAM_BINS + 1] +=
                    f64::from(at_or_zero(&frame.cr, chroma_x, chroma_y)) - 128.0;
            }
            count += 1;
        }
    }
    if count == 0 {
        return [0.0; SIGNATURE_LEN];
    }
    let scale = 1.0 / count as f64;
    for (index, bin) in bins.iter_mut().enumerate() {
        *bin = if index < HISTOGRAM_BINS {
            *bin * scale
        } else {
            *bin * scale / 128.0
        };
    }
    bins
}

fn distance(first: &Signature, second: &Signature) -> f64 {
    let histogram: f64 = first
        .iter()
        .zip(second)
        .take(HISTOGRAM_BINS)
        .map(|(a, b)| (a - b).abs())
        .sum();
    let chroma: f64 = first
        .iter()
        .zip(second)
        .skip(HISTOGRAM_BINS)
        .map(|(a, b)| (a - b).abs())
        .sum();
    0.7 * histogram / 2.0 + 0.3 * chroma
}
