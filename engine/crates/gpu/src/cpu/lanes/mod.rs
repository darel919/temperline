// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(target_arch = "aarch64")]
mod neon;
#[cfg(any(
    all(test, target_arch = "aarch64"),
    not(any(
        target_arch = "aarch64",
        all(target_arch = "wasm32", target_feature = "simd128")
    ))
))]
mod scalar;
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod simd128;
#[cfg(all(test, target_arch = "aarch64"))]
mod tests;

#[cfg(target_arch = "aarch64")]
pub(super) use neon::F4;
#[cfg(not(any(
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
pub(super) use scalar::F4;
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub(super) use simd128::F4;

pub(super) const LANES: usize = 4;

impl F4 {
    #[inline(always)]
    pub fn zero() -> Self {
        Self::splat(0.0)
    }

    #[inline(always)]
    pub fn mix(self, to: Self, amount: Self) -> Self {
        self + (to - self) * amount
    }

    #[inline(always)]
    pub fn clamp(self, low: Self, high: Self) -> Self {
        self.max(low).min(high)
    }

    #[inline(always)]
    pub fn counting(start: usize) -> Self {
        let start = start as f32;
        Self::new([start, start + 1.0, start + 2.0, start + 3.0])
    }

    #[inline(always)]
    pub fn gather(data: &[f32], index: [usize; LANES]) -> Self {
        Self::new(index.map(|at| data[at]))
    }
}
