// SPDX-License-Identifier: AGPL-3.0-only

use std::arch::aarch64::*;

use super::{Bytes, Floats, Residual};

#[derive(Debug, Clone, Copy)]
pub(crate) struct B8(uint8x8_t);

#[derive(Debug, Clone, Copy)]
pub(crate) struct B16(uint8x16_t);

impl Bytes for B8 {
    const LANES: usize = 8;

    #[inline]
    unsafe fn load(source: *const u8) -> Self {
        // SAFETY: the caller guarantees 8 readable bytes.
        Self(unsafe { vld1_u8(source) })
    }

    #[inline]
    unsafe fn store(self, target: *mut u8) {
        // SAFETY: the caller guarantees 8 writable bytes.
        unsafe { vst1_u8(target, self.0) }
    }

    #[inline]
    fn average(self, other: Self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe { vrhadd_u8(self.0, other.0) })
    }

    #[inline]
    fn average_of_four(a: Self, b: Self, c: Self, d: Self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe { vrshrn_n_u16::<2>(vaddq_u16(vaddl_u8(a.0, b.0), vaddl_u8(c.0, d.0))) })
    }
}

impl Bytes for B16 {
    const LANES: usize = 16;

    #[inline]
    unsafe fn load(source: *const u8) -> Self {
        // SAFETY: the caller guarantees 16 readable bytes.
        Self(unsafe { vld1q_u8(source) })
    }

    #[inline]
    unsafe fn store(self, target: *mut u8) {
        // SAFETY: the caller guarantees 16 writable bytes.
        unsafe { vst1q_u8(target, self.0) }
    }

    #[inline]
    fn average(self, other: Self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe { vrhaddq_u8(self.0, other.0) })
    }

    #[inline]
    fn average_of_four(a: Self, b: Self, c: Self, d: Self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe {
            let low = vaddq_u16(
                vaddl_u8(vget_low_u8(a.0), vget_low_u8(b.0)),
                vaddl_u8(vget_low_u8(c.0), vget_low_u8(d.0)),
            );
            let high = vaddq_u16(vaddl_high_u8(a.0, b.0), vaddl_high_u8(c.0, d.0));
            vrshrn_high_n_u16::<2>(vrshrn_n_u16::<2>(low), high)
        })
    }
}

impl Residual for B8 {
    #[inline]
    fn from_residual(residual: &[i16; 8]) -> [u8; 8] {
        let mut out = [0u8; 8];
        // SAFETY: both arrays hold exactly the eight lanes that are read and written.
        unsafe { vst1_u8(out.as_mut_ptr(), vqmovun_s16(vld1q_s16(residual.as_ptr()))) }
        out
    }

    #[inline]
    fn add_residual(predicted: &[u8; 8], residual: &[i16; 8]) -> [u8; 8] {
        let mut out = [0u8; 8];
        // SAFETY: all three arrays hold exactly the eight lanes that are read and written.
        unsafe {
            let wide = vreinterpretq_s16_u16(vmovl_u8(vld1_u8(predicted.as_ptr())));
            vst1_u8(
                out.as_mut_ptr(),
                vqmovun_s16(vqaddq_s16(wide, vld1q_s16(residual.as_ptr()))),
            );
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct F4(float32x4_t);

impl Floats for F4 {
    #[inline]
    fn load(values: &[f32; 4]) -> Self {
        // SAFETY: the array holds exactly four lanes.
        Self(unsafe { vld1q_f32(values.as_ptr()) })
    }

    #[inline]
    fn scaled(self, factor: f32) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe { vmulq_n_f32(self.0, factor) })
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe { vaddq_f32(self.0, other.0) })
    }

    #[inline]
    fn minus(self, other: Self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe { vsubq_f32(self.0, other.0) })
    }

    #[inline]
    fn reversed(self) -> Self {
        // SAFETY: NEON is mandatory on aarch64.
        Self(unsafe {
            let pairs = vrev64q_f32(self.0);
            vextq_f32::<2>(pairs, pairs)
        })
    }

    #[inline]
    fn rounded(low: Self, high: Self) -> [i16; 8] {
        let mut out = [0i16; 8];
        // SAFETY: the array holds exactly the eight lanes that are written.
        unsafe {
            let narrow = vqmovn_high_s32(vqmovn_s32(vcvtaq_s32_f32(low.0)), vcvtaq_s32_f32(high.0));
            let clamped = vmaxq_s16(vminq_s16(narrow, vdupq_n_s16(255)), vdupq_n_s16(-256));
            vst1q_s16(out.as_mut_ptr(), clamped);
        }
        out
    }
}
