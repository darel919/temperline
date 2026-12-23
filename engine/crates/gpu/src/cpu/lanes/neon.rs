// SPDX-License-Identifier: AGPL-3.0-only

use std::arch::aarch64::*;
use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy)]
pub struct F4(float32x4_t);

macro_rules! operator {
    ($trait:ident, $name:ident, $intrinsic:ident) => {
        impl $trait for F4 {
            type Output = Self;

            #[inline(always)]
            fn $name(self, other: Self) -> Self {
                // SAFETY: NEON is part of the aarch64 baseline.
                Self(unsafe { $intrinsic(self.0, other.0) })
            }
        }
    };
}

operator!(Add, add, vaddq_f32);
operator!(Sub, sub, vsubq_f32);
operator!(Mul, mul, vmulq_f32);
operator!(Div, div, vdivq_f32);

// SAFETY: every block below needs only baseline NEON, and each load or store goes through an array reference of the exact size.
impl F4 {
    #[inline(always)]
    pub fn new(values: [f32; 4]) -> Self {
        Self::load(&values)
    }

    #[inline(always)]
    pub fn splat(value: f32) -> Self {
        Self(unsafe { vdupq_n_f32(value) })
    }

    #[inline(always)]
    pub fn load(values: &[f32; 4]) -> Self {
        Self(unsafe { vld1q_f32(values.as_ptr()) })
    }

    #[inline(always)]
    pub fn store(self, values: &mut [f32; 4]) {
        unsafe { vst1q_f32(values.as_mut_ptr(), self.0) }
    }

    #[inline(always)]
    pub fn array(self) -> [f32; 4] {
        let mut values = [0.0; 4];
        self.store(&mut values);
        values
    }

    #[inline(always)]
    pub fn min(self, other: Self) -> Self {
        Self(unsafe { vminq_f32(self.0, other.0) })
    }

    #[inline(always)]
    pub fn max(self, other: Self) -> Self {
        Self(unsafe { vmaxq_f32(self.0, other.0) })
    }

    #[inline(always)]
    pub fn abs(self) -> Self {
        Self(unsafe { vabsq_f32(self.0) })
    }

    #[inline(always)]
    pub fn floor(self) -> Self {
        Self(unsafe { vrndmq_f32(self.0) })
    }

    #[inline(always)]
    pub fn round(self) -> Self {
        Self(unsafe { vrndaq_f32(self.0) })
    }

    #[inline(always)]
    pub fn less(self, other: Self) -> uint32x4_t {
        unsafe { vcltq_f32(self.0, other.0) }
    }

    #[inline(always)]
    pub fn same(self, other: Self) -> bool {
        unsafe { vminvq_u32(vceqq_f32(self.0, other.0)) == u32::MAX }
    }

    #[inline(always)]
    pub fn first(self) -> f32 {
        unsafe { vgetq_lane_f32::<0>(self.0) }
    }

    #[inline(always)]
    pub fn select(mask: uint32x4_t, yes: Self, no: Self) -> Self {
        Self(unsafe { vbslq_f32(mask, yes.0, no.0) })
    }

    #[inline(always)]
    pub fn either(first: uint32x4_t, second: uint32x4_t) -> uint32x4_t {
        unsafe { vorrq_u32(first, second) }
    }

    #[inline(always)]
    pub fn transpose([a, b, c, d]: [Self; 4]) -> [Self; 4] {
        unsafe {
            let low = vtrnq_f32(a.0, b.0);
            let high = vtrnq_f32(c.0, d.0);
            [
                Self(vcombine_f32(vget_low_f32(low.0), vget_low_f32(high.0))),
                Self(vcombine_f32(vget_low_f32(low.1), vget_low_f32(high.1))),
                Self(vcombine_f32(vget_high_f32(low.0), vget_high_f32(high.0))),
                Self(vcombine_f32(vget_high_f32(low.1), vget_high_f32(high.1))),
            ]
        }
    }

    #[inline(always)]
    pub fn unzip(first: Self, second: Self) -> [Self; 2] {
        unsafe {
            [
                Self(vuzp1q_f32(first.0, second.0)),
                Self(vuzp2q_f32(first.0, second.0)),
            ]
        }
    }

    #[inline(always)]
    pub fn pairs(low: &[f32; 2], high: &[f32; 2]) -> Self {
        unsafe {
            Self(vcombine_f32(
                vld1_f32(low.as_ptr()),
                vld1_f32(high.as_ptr()),
            ))
        }
    }

    #[inline(always)]
    pub fn deinterleave(values: &[f32; 16]) -> [Self; 4] {
        let float32x4x4_t(a, b, c, d) = unsafe { vld4q_f32(values.as_ptr()) };
        [Self(a), Self(b), Self(c), Self(d)]
    }
}
