// SPDX-License-Identifier: AGPL-3.0-only

use std::arch::wasm32::*;

use super::{Bytes, Floats, Residual};

#[derive(Debug, Clone, Copy)]
pub(crate) struct B8(v128);

#[derive(Debug, Clone, Copy)]
pub(crate) struct B16(v128);

fn four_average(a: v128, b: v128, c: v128, d: v128) -> v128 {
    let two = u16x8_splat(2);
    let low = u16x8_add(
        u16x8_add(u16x8_extend_low_u8x16(a), u16x8_extend_low_u8x16(b)),
        u16x8_add(u16x8_extend_low_u8x16(c), u16x8_extend_low_u8x16(d)),
    );
    let high = u16x8_add(
        u16x8_add(u16x8_extend_high_u8x16(a), u16x8_extend_high_u8x16(b)),
        u16x8_add(u16x8_extend_high_u8x16(c), u16x8_extend_high_u8x16(d)),
    );
    u8x16_narrow_i16x8(
        u16x8_shr(u16x8_add(low, two), 2),
        u16x8_shr(u16x8_add(high, two), 2),
    )
}

impl Bytes for B8 {
    const LANES: usize = 8;

    #[inline]
    unsafe fn load(source: *const u8) -> Self {
        // SAFETY: the caller guarantees 8 readable bytes.
        Self(unsafe { v128_load64_zero(source.cast()) })
    }

    #[inline]
    unsafe fn store(self, target: *mut u8) {
        // SAFETY: the caller guarantees 8 writable bytes.
        unsafe { v128_store64_lane::<0>(self.0, target.cast()) }
    }

    #[inline]
    fn average(self, other: Self) -> Self {
        Self(u8x16_avgr(self.0, other.0))
    }

    #[inline]
    fn average_of_four(a: Self, b: Self, c: Self, d: Self) -> Self {
        Self(four_average(a.0, b.0, c.0, d.0))
    }
}

impl Bytes for B16 {
    const LANES: usize = 16;

    #[inline]
    unsafe fn load(source: *const u8) -> Self {
        // SAFETY: the caller guarantees 16 readable bytes.
        Self(unsafe { v128_load(source.cast()) })
    }

    #[inline]
    unsafe fn store(self, target: *mut u8) {
        // SAFETY: the caller guarantees 16 writable bytes.
        unsafe { v128_store(target.cast(), self.0) }
    }

    #[inline]
    fn average(self, other: Self) -> Self {
        Self(u8x16_avgr(self.0, other.0))
    }

    #[inline]
    fn average_of_four(a: Self, b: Self, c: Self, d: Self) -> Self {
        Self(four_average(a.0, b.0, c.0, d.0))
    }
}

fn store_narrow(value: v128) -> [u8; 8] {
    let mut out = [0u8; 8];
    // SAFETY: the array holds exactly the eight bytes that are written.
    unsafe { v128_store64_lane::<0>(u8x16_narrow_i16x8(value, value), out.as_mut_ptr().cast()) }
    out
}

impl Residual for B8 {
    fn from_residual(residual: &[i16; 8]) -> [u8; 8] {
        // SAFETY: the array holds exactly eight lanes.
        store_narrow(unsafe { v128_load(residual.as_ptr().cast()) })
    }

    fn add_residual(predicted: &[u8; 8], residual: &[i16; 8]) -> [u8; 8] {
        // SAFETY: both arrays hold exactly the lanes that are read.
        let (wide, added) = unsafe {
            (
                u16x8_load_extend_u8x8(predicted.as_ptr()),
                v128_load(residual.as_ptr().cast()),
            )
        };
        store_narrow(i16x8_add_sat(wide, added))
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct F4(v128);

fn round_away(value: v128) -> v128 {
    let half = v128_or(
        v128_and(value, u32x4_splat(0x8000_0000)),
        f32x4_splat(0.499_999_97),
    );
    i32x4_trunc_sat_f32x4(f32x4_add(value, half))
}

impl Floats for F4 {
    #[inline]
    fn load(values: &[f32; 4]) -> Self {
        // SAFETY: the array holds exactly four lanes.
        Self(unsafe { v128_load(values.as_ptr().cast()) })
    }

    #[inline]
    fn scaled(self, factor: f32) -> Self {
        Self(f32x4_mul(self.0, f32x4_splat(factor)))
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        Self(f32x4_add(self.0, other.0))
    }

    #[inline]
    fn minus(self, other: Self) -> Self {
        Self(f32x4_sub(self.0, other.0))
    }

    #[inline]
    fn reversed(self) -> Self {
        Self(i32x4_shuffle::<3, 2, 1, 0>(self.0, self.0))
    }

    #[inline]
    fn rounded(low: Self, high: Self) -> [i16; 8] {
        let narrow = i16x8_narrow_i32x4(round_away(low.0), round_away(high.0));
        let clamped = i16x8_max(i16x8_min(narrow, i16x8_splat(255)), i16x8_splat(-256));
        let mut out = [0i16; 8];
        // SAFETY: the array holds exactly the eight lanes that are written.
        unsafe { v128_store(out.as_mut_ptr().cast(), clamped) }
        out
    }
}
