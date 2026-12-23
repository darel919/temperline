// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index};
use super::lanes::{F4, LANES};

#[inline(always)]
pub(super) fn load(line: &[f32], start: isize) -> F4 {
    let inside = usize::try_from(start)
        .ok()
        .and_then(|start| line.get(start..))
        .and_then(<[f32]>::first_chunk);
    match inside {
        Some(values) => F4::load(values),
        None => F4::gather(line, indices(start, 1, line.len())),
    }
}

#[inline(always)]
pub(super) fn indices(start: isize, step: isize, length: usize) -> [usize; LANES] {
    std::array::from_fn(|lane| clamp_index(start + lane as isize * step, length))
}

#[inline(always)]
pub(super) fn store(row: &mut [f32], mut work: impl FnMut(usize) -> F4) {
    let (chunks, rest) = row.as_chunks_mut::<LANES>();
    let done = chunks.len() * LANES;
    for (index, chunk) in chunks.iter_mut().enumerate() {
        work(index * LANES).store(chunk);
    }
    if !rest.is_empty() {
        rest.copy_from_slice(&work(done).array()[..rest.len()]);
    }
}

#[inline(always)]
pub(super) fn store_texels<const CHANNELS: usize>(
    row: &mut [f32],
    mut work: impl FnMut(usize) -> [F4; CHANNELS],
) {
    for (index, chunk) in row.chunks_mut(LANES * CHANNELS).enumerate() {
        let values = work(index * LANES).map(F4::array);
        for (lane, texel) in chunk.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
            for (value, channel) in texel.iter_mut().zip(&values) {
                *value = channel[lane];
            }
        }
    }
}

#[inline(always)]
pub(super) fn is_uniform(index: &[usize; LANES]) -> bool {
    index[1] == index[0] && index[2] == index[0] && index[3] == index[0]
}

#[derive(Clone, Copy)]
pub(super) enum Span {
    Run(usize),
    Level(usize, usize),
    Each([usize; LANES], [usize; LANES]),
}

impl Span {
    #[inline(always)]
    pub fn corners(self) -> ([usize; LANES], [usize; LANES]) {
        match self {
            Self::Run(start) => (
                std::array::from_fn(|lane| start + lane),
                std::array::from_fn(|lane| start + lane + 1),
            ),
            Self::Level(low, high) => ([low; LANES], [high; LANES]),
            Self::Each(low, high) => (low, high),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Axis {
    pub span: Span,
    pub fraction: F4,
}

impl Axis {
    #[inline(always)]
    pub fn new(position: F4, length: usize) -> Self {
        let origin = position - F4::splat(0.5);
        let floor = origin.floor();
        let first = floor.first();
        let inside = |last: usize| first >= 0.0 && (first as usize) < last;
        let ramp = F4::new([0.0, 1.0, 2.0, 3.0]);
        let span = if floor.same(F4::splat(first) + ramp) && inside(length.saturating_sub(LANES)) {
            Span::Run(first as usize)
        } else if floor.same(F4::splat(first)) {
            let index = first as isize;
            Span::Level(
                clamp_index(index, length),
                clamp_index(index.saturating_add(1), length),
            )
        } else {
            let index = floor.array().map(|value| value as isize);
            Span::Each(
                index.map(|index| clamp_index(index, length)),
                index.map(|index| clamp_index(index.saturating_add(1), length)),
            )
        };
        Self {
            span,
            fraction: origin - floor,
        }
    }
}

#[inline(always)]
fn line(
    image: &CpuImage,
    rows: &[usize; LANES],
    low: &[usize; LANES],
    high: &[usize; LANES],
) -> [F4; 2] {
    let width = image.width;
    let start: [usize; LANES] = std::array::from_fn(|lane| rows[lane] * width + low[lane]);
    if (0..LANES).fold(true, |paired, lane| paired & (high[lane] == low[lane] + 1)) {
        let pair = |lane: usize| -> [f32; 2] {
            let (pairs, _) = image.data[start[lane]..start[lane] + 2].as_chunks();
            pairs[0]
        };
        return F4::unzip(F4::pairs(&pair(0), &pair(1)), F4::pairs(&pair(2), &pair(3)));
    }
    [
        F4::gather(&image.data, start),
        F4::gather(
            &image.data,
            std::array::from_fn(|lane| rows[lane] * width + high[lane]),
        ),
    ]
}

#[inline(always)]
fn run(image: &CpuImage, row: usize, column: usize) -> [F4; 2] {
    let start = row * image.width + column;
    [
        load(&image.data, start as isize),
        load(&image.data, start as isize + 1),
    ]
}

#[inline(always)]
pub(super) fn sample(image: &CpuImage, across: &Axis, down: &Axis) -> F4 {
    let [[top_left, top_right], [bottom_left, bottom_right]] = match (across.span, down.span) {
        (Span::Run(column), Span::Level(top, bottom)) => {
            [run(image, top, column), run(image, bottom, column)]
        }
        (columns, rows) => {
            let ((low, high), (top, bottom)) = (columns.corners(), rows.corners());
            [
                line(image, &top, &low, &high),
                line(image, &bottom, &low, &high),
            ]
        }
    };
    let upper = top_left.mix(top_right, across.fraction);
    let lower = bottom_left.mix(bottom_right, across.fraction);
    upper.mix(lower, down.fraction)
}

#[inline(always)]
pub(super) fn sample_at(image: &CpuImage, x: F4, y: F4) -> F4 {
    sample(
        image,
        &Axis::new(x, image.width),
        &Axis::new(y, image.height),
    )
}

#[inline(always)]
pub(super) fn smoothstep(low: f32, high: f32, value: F4) -> F4 {
    let amount =
        ((value - F4::splat(low)) / F4::splat(high - low)).clamp(F4::zero(), F4::splat(1.0));
    amount * amount * (F4::splat(3.0) - F4::splat(2.0) * amount)
}

#[inline(always)]
pub(super) fn realness(position: F4, parity: usize) -> F4 {
    let distance = position - F4::splat(parity as f32);
    let wrapped = distance - F4::splat(2.0) * (distance / F4::splat(2.0) + F4::splat(0.5)).floor();
    F4::splat(1.0) - wrapped.abs()
}

#[inline(always)]
pub(super) fn gaussian(exponent: F4) -> F4 {
    F4::new(exponent.array().map(f32::exp))
}
