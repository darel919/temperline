// SPDX-License-Identifier: AGPL-3.0-only

use std::arch::wasm32::*;
use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy)]
pub struct F4(v128);

macro_rules! operator {
    ($trait:ident, $name:ident, $intrinsic:ident) => {
        impl $trait for F4 {
            type Output = Self;

            #[inline(always)]
            fn $name(self, other: Self) -> Self {
                Self($intrinsic(self.0, other.0))
            }
        }
    };
}

operator!(Add, add, f32x4_add);
operator!(Sub, sub, f32x4_sub);
operator!(Mul, mul, f32x4_mul);
operator!(Div, div, f32x4_div);

impl F4 {
    #[inline(always)]
    pub fn new([a, b, c, d]: [f32; 4]) -> Self {
        Self(f32x4(a, b, c, d))
    }

    #[inline(always)]
    pub fn splat(value: f32) -> Self {
        Self(f32x4_splat(value))
    }

    #[inline(always)]
    pub fn load(values: &[f32; 4]) -> Self {
        // SAFETY: the reference covers 16 readable bytes and `v128_load` needs no alignment.
        Self(unsafe { v128_load(values.as_ptr().cast()) })
    }

    #[inline(always)]
    pub fn store(self, values: &mut [f32; 4]) {
        // SAFETY: the reference covers 16 writable bytes and `v128_store` needs no alignment.
        unsafe { v128_store(values.as_mut_ptr().cast(), self.0) }
    }

    #[inline(always)]
    pub fn array(self) -> [f32; 4] {
        let mut values = [0.0; 4];
        self.store(&mut values);
        values
    }

    #[inline(always)]
    pub fn min(self, other: Self) -> Self {
        Self(f32x4_pmin(self.0, other.0))
    }

    #[inline(always)]
    pub fn max(self, other: Self) -> Self {
        Self(f32x4_pmax(self.0, other.0))
    }

    #[inline(always)]
    pub fn abs(self) -> Self {
        Self(f32x4_abs(self.0))
    }

    #[inline(always)]
    pub fn floor(self) -> Self {
        Self(f32x4_floor(self.0))
    }

    #[inline(always)]
    pub fn round(self) -> Self {
        let below_half = f32x4_splat(0.5f32.next_down());
        let sign = v128_and(self.0, u32x4_splat(1 << 31));
        Self(f32x4_trunc(f32x4_add(self.0, v128_or(below_half, sign))))
    }

    #[inline(always)]
    pub fn less(self, other: Self) -> v128 {
        f32x4_lt(self.0, other.0)
    }

    #[inline(always)]
    pub fn same(self, other: Self) -> bool {
        u32x4_all_true(f32x4_eq(self.0, other.0))
    }

    #[inline(always)]
    pub fn first(self) -> f32 {
        f32x4_extract_lane::<0>(self.0)
    }

    #[inline(always)]
    pub fn select(mask: v128, yes: Self, no: Self) -> Self {
        Self(v128_bitselect(yes.0, no.0, mask))
    }

    #[inline(always)]
    pub fn either(first: v128, second: v128) -> v128 {
        v128_or(first, second)
    }

    #[inline(always)]
    pub fn transpose([a, b, c, d]: [Self; 4]) -> [Self; 4] {
        let low = i32x4_shuffle::<0, 4, 1, 5>(a.0, b.0);
        let high = i32x4_shuffle::<0, 4, 1, 5>(c.0, d.0);
        let upper = i32x4_shuffle::<2, 6, 3, 7>(a.0, b.0);
        let lower = i32x4_shuffle::<2, 6, 3, 7>(c.0, d.0);
        [
            Self(i64x2_shuffle::<0, 2>(low, high)),
            Self(i64x2_shuffle::<1, 3>(low, high)),
            Self(i64x2_shuffle::<0, 2>(upper, lower)),
            Self(i64x2_shuffle::<1, 3>(upper, lower)),
        ]
    }

    #[inline(always)]
    pub fn unzip(first: Self, second: Self) -> [Self; 2] {
        [
            Self(i32x4_shuffle::<0, 2, 4, 6>(first.0, second.0)),
            Self(i32x4_shuffle::<1, 3, 5, 7>(first.0, second.0)),
        ]
    }

    #[inline(always)]
    pub fn pairs(low: &[f32; 2], high: &[f32; 2]) -> Self {
        Self::new([low[0], low[1], high[0], high[1]])
    }

    #[inline(always)]
    pub fn deinterleave(values: &[f32; 16]) -> [Self; 4] {
        let (rows, _) = values.as_chunks::<4>();
        Self::transpose([0, 1, 2, 3].map(|row| Self::load(&rows[row])))
    }

    #[inline(always)]
    pub fn neighbours(self, length: usize) -> [[usize; 4]; 2] {
        let last = i32x4_splat(i32::try_from(length.saturating_sub(1)).unwrap_or(i32::MAX));
        let first = i32x4_splat(0);
        let index = i32x4_min(i32x4_trunc_sat_f32x4(f32x4_floor(self.0)), last);
        let next = i32x4_min(i32x4_add(index, i32x4_splat(1)), last);
        [index, next].map(|value| {
            let value = i32x4_max(value, first);
            [
                i32x4_extract_lane::<0>(value) as usize,
                i32x4_extract_lane::<1>(value) as usize,
                i32x4_extract_lane::<2>(value) as usize,
                i32x4_extract_lane::<3>(value) as usize,
            ]
        })
    }
}
