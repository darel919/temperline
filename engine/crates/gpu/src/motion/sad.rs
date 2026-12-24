// SPDX-License-Identifier: AGPL-3.0-only

pub(super) const COLUMNS: usize = 16;
pub(super) const ROWS: usize = 8;

pub(super) type Block = [[u8; COLUMNS]; ROWS];

#[cfg(target_arch = "aarch64")]
const SPAN: usize = 2 * (ROWS - 1);

pub(super) fn load(plane: &[u8], pitch: usize) -> Block {
    std::array::from_fn(|row| {
        let mut line = [0; COLUMNS];
        line.copy_from_slice(&plane[2 * row * pitch..][..COLUMNS]);
        line
    })
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(super) fn difference(block: &Block, plane: &[u8], pitch: usize) -> u32 {
    use std::arch::aarch64::{vabdq_u8, vaddlvq_u16, vaddq_u16, vdupq_n_u16, vld1q_u8, vpadalq_u8};
    let inside = &plane[..SPAN * pitch + COLUMNS];
    // SAFETY: NEON is part of aarch64. `inside` was just checked to hold the last row's 16 bytes,
    // which is the furthest any load reaches, and every row of `block` is 16 bytes long.
    unsafe {
        let mut sums = [vdupq_n_u16(0); 2];
        for (row, own) in block.iter().enumerate() {
            let other = vld1q_u8(inside.as_ptr().add(2 * row * pitch));
            let apart = vabdq_u8(vld1q_u8(own.as_ptr()), other);
            sums[row % 2] = vpadalq_u8(sums[row % 2], apart);
        }
        vaddlvq_u16(vaddq_u16(sums[0], sums[1]))
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[inline(always)]
pub(super) fn difference(block: &Block, plane: &[u8], pitch: usize) -> u32 {
    use std::arch::wasm32::{
        u8x16_sub_sat, u16x8_add, u16x8_extadd_pairwise_u8x16, u16x8_splat,
        u32x4_extadd_pairwise_u16x8, u32x4_extract_lane, v128_load, v128_or,
    };
    let inside = &plane[..2 * (ROWS - 1) * pitch + COLUMNS];
    // SAFETY: the build enables simd128. `inside` was just checked to hold the last row's 16
    // bytes, which is the furthest any load reaches, and every row of `block` is 16 bytes long.
    let sums = unsafe {
        let mut sums = [u16x8_splat(0); 2];
        for (row, own) in block.iter().enumerate() {
            let own = v128_load(own.as_ptr().cast());
            let other = v128_load(inside.as_ptr().add(2 * row * pitch).cast());
            let apart = v128_or(u8x16_sub_sat(own, other), u8x16_sub_sat(other, own));
            sums[row % 2] = u16x8_add(sums[row % 2], u16x8_extadd_pairwise_u8x16(apart));
        }
        sums
    };
    let wide = u32x4_extadd_pairwise_u16x8(u16x8_add(sums[0], sums[1]));
    u32x4_extract_lane::<0>(wide)
        + u32x4_extract_lane::<1>(wide)
        + u32x4_extract_lane::<2>(wide)
        + u32x4_extract_lane::<3>(wide)
}

#[cfg(not(any(
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
pub(super) fn difference(block: &Block, plane: &[u8], pitch: usize) -> u32 {
    block
        .iter()
        .enumerate()
        .flat_map(|(row, own)| own.iter().zip(&plane[2 * row * pitch..][..COLUMNS]))
        .map(|(&own, &other)| u32::from(own.abs_diff(other)))
        .sum()
}
