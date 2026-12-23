// SPDX-License-Identifier: AGPL-3.0-only

use super::image::CpuImage;
use super::lanes::{F4, LANES};
use super::sample::{load, smoothstep, store};
use super::threads::for_rows;

const BINOMIAL: [f32; 5] = [1.0, 4.0, 6.0, 4.0, 1.0];
const RINGING: f32 = 0.006;

#[inline(always)]
fn soft(value: F4, threshold: f32) -> F4 {
    let beyond = (value.abs() - F4::splat(threshold)).max(F4::zero());
    F4::select(value.less(F4::zero()), F4::zero() - beyond, beyond)
}

fn sharpened(lines: &[&[f32]; 5], x: isize, strength: f32, noise: f32) -> F4 {
    let centre = load(lines[2], x);
    let (mut low, mut high) = (centre, centre);
    let (mut near, mut wide) = (F4::zero(), F4::zero());
    for dy in -2isize..=2 {
        let line = lines[(dy + 2) as usize];
        for dx in -2isize..=2 {
            let value = load(line, x + dx);
            wide = wide
                + value
                    * F4::splat(BINOMIAL[(dx + 2) as usize])
                    * F4::splat(BINOMIAL[(dy + 2) as usize])
                    * F4::splat(1.0 / 256.0);
            if dx.abs() <= 1 && dy.abs() <= 1 {
                let weight = ((2 - dx.abs()) * (2 - dy.abs())) as f32;
                near = near + value * F4::splat(weight) * F4::splat(1.0 / 16.0);
                (low, high) = (low.min(value), high.max(value));
            }
        }
    }
    let detail =
        soft(centre - near, noise) * F4::splat(0.7) + soft(near - wide, noise) * F4::splat(0.5);
    let shade = smoothstep(0.08, 0.25, centre);
    let result =
        centre + detail * F4::splat(strength) * (F4::splat(0.35) + F4::splat(0.65) * shade);
    result
        .max(low - F4::splat(RINGING))
        .min(high + F4::splat(RINGING))
}

pub(super) fn sharpen(source: &CpuImage, strength: f32, noise: f32, target: &mut CpuImage) {
    target.render(|y, out| {
        let lines: [&[f32]; 5] =
            std::array::from_fn(|row| source.clamped_row(y as isize + row as isize - 2));
        store(out, |x| sharpened(&lines, x as isize, strength, noise));
    });
}

fn dither(first: usize, channels: usize, y: usize) -> F4 {
    let x = F4::new(std::array::from_fn(|lane| {
        ((first + lane) / channels) as f32
    }));
    let hash = x * F4::splat(0.754_877_7) + F4::splat(y as f32 * 0.569_840_3);
    (hash - hash.floor()) - F4::splat(0.5)
}

pub(super) fn quantise(source: &CpuImage, ten_bit: bool) -> Vec<u8> {
    let (scale, maximum) = if ten_bit {
        (1020.0, 1023.0)
    } else {
        (255.0, 255.0)
    };
    let bytes = if ten_bit { 2 } else { 1 };
    let (stride, channels) = (source.stride(), source.channels);
    let mut result = vec![0; source.data.len() * bytes];
    for_rows(&mut result, stride * bytes, |y, out| {
        let line = source.row(y);
        for (index, codes) in out.chunks_mut(LANES * bytes).enumerate() {
            let first = index * LANES;
            let shifted =
                load(line, first as isize) * F4::splat(scale) + dither(first, channels, y);
            let quantised = (shifted + F4::splat(0.5))
                .floor()
                .clamp(F4::zero(), F4::splat(maximum))
                .array();
            for (code, value) in codes.chunks_exact_mut(bytes).zip(quantised) {
                let value = value as u16;
                if ten_bit {
                    code.copy_from_slice(&(value << 6).to_le_bytes());
                } else {
                    code.fill(value as u8);
                }
            }
        }
    });
    result
}
