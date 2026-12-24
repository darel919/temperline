// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{OutputFrame, Raster};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyPicture {
    pub size: Raster,
    pub nv12: Vec<u8>,
}

struct Plane<'a> {
    samples: &'a [u8],
    stride: usize,
    channels: usize,
}

struct Half {
    columns: usize,
    rows: usize,
    left: usize,
    stride: usize,
}

fn halve(source: Plane<'_>, target: &mut [u8], half: Half) {
    let channels = source.channels;
    let pairs = source.samples.chunks_exact(source.stride * 2);
    let lines = target.chunks_exact_mut(half.stride);
    for (pair, line) in pairs.zip(lines).take(half.rows) {
        let (upper, lower) = pair.split_at(source.stride);
        let width = half.columns * channels;
        let into = &mut line[half.left..half.left + width];
        for (index, sample) in into.iter_mut().enumerate() {
            let first = index / channels * 2 * channels + index % channels;
            let sum = u16::from(upper[first])
                + u16::from(upper[first + channels])
                + u16::from(lower[first])
                + u16::from(lower[first + channels]);
            *sample = ((sum + 2) / 4) as u8;
        }
    }
}

fn fits(frame: &OutputFrame) -> bool {
    let samples = frame.size.width * frame.size.height;
    !frame.ten_bit && frame.luma.len() == samples && frame.chroma.len() == samples / 2
}

pub fn side_by_side(before: &OutputFrame, after: &OutputFrame) -> Option<ProxyPicture> {
    if before.size != after.size || !fits(before) || !fits(after) {
        return None;
    }
    let source = after.size.width;
    let width = (source / 2) & !1;
    let height = (after.size.height / 2) & !1;
    if width == 0 || height == 0 {
        return None;
    }
    let stride = width * 2;
    let mut nv12 = vec![0; stride * height * 3 / 2];
    let (luma, chroma) = nv12.split_at_mut(stride * height);
    for (frame, left) in [(before, 0), (after, width)] {
        let plane = |samples, channels| Plane {
            samples,
            stride: source,
            channels,
        };
        let half = |columns, rows| Half {
            columns,
            rows,
            left,
            stride,
        };
        halve(plane(&frame.luma, 1), luma, half(width, height));
        halve(plane(&frame.chroma, 2), chroma, half(width / 2, height / 2));
    }
    Some(ProxyPicture {
        size: Raster::new(stride, height),
        nv12,
    })
}
