// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Plane, Rational, VideoFrame};

pub fn plane(width: usize, height: usize, sample: impl Fn(usize, usize) -> u8) -> Plane {
    let samples = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| sample(x, y))
        .collect();
    Plane {
        width,
        height,
        samples,
    }
}

pub fn frame(luma: Plane, cb: u8, cr: u8, time: i64) -> VideoFrame {
    let width = (luma.width / 2).max(1);
    let height = (luma.height / 2).max(1);
    VideoFrame {
        luma,
        cb: Plane::filled(width, height, cb),
        cr: Plane::filled(width, height, cr),
        presentation_time: Rational::new(time, 25),
        top_field_first: true,
        repeat_first_field: false,
        is_progressive: false,
        is_damaged: false,
    }
}

pub fn uniform(luma: u8, time: i64) -> VideoFrame {
    frame(Plane::filled(64, 48, luma), 128, 128, time)
}

pub fn gradient(cb: u8, cr: u8, time: i64) -> VideoFrame {
    let luma = plane(64, 48, |x, y| ((x * 4 + y * 2) % 256) as u8);
    frame(luma, cb, cr, time)
}

pub fn bordered(luma: u8, border: usize) -> VideoFrame {
    let (width, height) = (64, 48);
    let inside = |x: usize, y: usize| {
        x >= border && x < width - border && y >= border && y < height - border
    };
    let luma = plane(width, height, |x, y| if inside(x, y) { luma } else { 0 });
    frame(luma, 128, 128, 0)
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        let unit = (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        low + (high - low) * unit
    }

    pub fn index(&mut self, count: usize) -> usize {
        (self.next_u64() % count as u64) as usize
    }

    pub fn flag(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}
