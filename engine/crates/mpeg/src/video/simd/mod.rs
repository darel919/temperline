// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(target_arch = "aarch64")]
pub(crate) mod neon;
#[cfg(any(
    test,
    not(any(
        target_arch = "aarch64",
        all(target_arch = "wasm32", target_feature = "simd128")
    ))
))]
pub(crate) mod scalar;
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub(crate) mod wasm;

#[cfg(target_arch = "aarch64")]
pub(crate) use neon::{B8, B16, F4};
#[cfg(not(any(
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
pub(crate) use scalar::{B8, B16, F4};
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub(crate) use wasm::{B8, B16, F4};

pub(crate) trait Bytes: Copy {
    const LANES: usize;

    unsafe fn load(source: *const u8) -> Self;

    unsafe fn store(self, target: *mut u8);

    fn average(self, other: Self) -> Self;

    fn average_of_four(a: Self, b: Self, c: Self, d: Self) -> Self;
}

pub(crate) trait Residual {
    fn from_residual(residual: &[i16; 8]) -> [u8; 8];

    fn add_residual(predicted: &[u8; 8], residual: &[i16; 8]) -> [u8; 8];
}

pub(crate) trait Floats: Copy {
    fn load(values: &[f32; 4]) -> Self;

    fn scaled(self, factor: f32) -> Self;

    fn plus(self, other: Self) -> Self;

    fn minus(self, other: Self) -> Self;

    fn reversed(self) -> Self;

    fn rounded(low: Self, high: Self) -> [i16; 8];
}
