// SPDX-License-Identifier: AGPL-3.0-only

use std::array::from_fn;

use super::{Bytes, Floats, Residual};

#[derive(Debug, Clone, Copy)]
pub(crate) struct B8([u8; 8]);

#[derive(Debug, Clone, Copy)]
pub(crate) struct B16([u8; 16]);

macro_rules! bytes {
    ($name:ident, $lanes:literal) => {
        impl Bytes for $name {
            const LANES: usize = $lanes;

            #[inline]
            unsafe fn load(source: *const u8) -> Self {
                // SAFETY: the caller guarantees LANES readable bytes; u8 arrays have no alignment requirement.
                Self(unsafe { source.cast::<[u8; $lanes]>().read() })
            }

            #[inline]
            unsafe fn store(self, target: *mut u8) {
                // SAFETY: the caller guarantees LANES writable bytes; u8 arrays have no alignment requirement.
                unsafe { target.cast::<[u8; $lanes]>().write(self.0) }
            }

            #[inline]
            fn average(self, other: Self) -> Self {
                Self(from_fn(|i| {
                    ((u16::from(self.0[i]) + u16::from(other.0[i]) + 1) >> 1) as u8
                }))
            }

            #[inline]
            fn average_of_four(a: Self, b: Self, c: Self, d: Self) -> Self {
                Self(from_fn(|i| {
                    let sum = u16::from(a.0[i])
                        + u16::from(b.0[i])
                        + u16::from(c.0[i])
                        + u16::from(d.0[i]);
                    ((sum + 2) >> 2) as u8
                }))
            }
        }
    };
}

bytes!(B8, 8);
bytes!(B16, 16);

impl Residual for B8 {
    fn from_residual(residual: &[i16; 8]) -> [u8; 8] {
        from_fn(|i| residual[i].clamp(0, 255) as u8)
    }

    fn add_residual(predicted: &[u8; 8], residual: &[i16; 8]) -> [u8; 8] {
        from_fn(|i| (i16::from(predicted[i]).saturating_add(residual[i])).clamp(0, 255) as u8)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct F4([f32; 4]);

impl Floats for F4 {
    #[inline]
    fn load(values: &[f32; 4]) -> Self {
        Self(*values)
    }

    #[inline]
    fn scaled(self, factor: f32) -> Self {
        Self(self.0.map(|value| value * factor))
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        Self(from_fn(|i| self.0[i] + other.0[i]))
    }

    #[inline]
    fn minus(self, other: Self) -> Self {
        Self(from_fn(|i| self.0[i] - other.0[i]))
    }

    #[inline]
    fn reversed(self) -> Self {
        Self(from_fn(|i| self.0[3 - i]))
    }

    fn rounded(low: Self, high: Self) -> [i16; 8] {
        from_fn(|i| {
            let value = if i < 4 { low.0[i] } else { high.0[i - 4] };
            value.round().clamp(-256.0, 255.0) as i16
        })
    }
}
