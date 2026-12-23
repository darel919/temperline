// SPDX-License-Identifier: AGPL-3.0-only

mod bits;
mod blocks;
mod clock;
mod coefficient_tables;
mod decoder;
mod frame;
mod headers;
mod idct;
mod macroblock;
mod macroblock_tables;
mod motion;
#[cfg(not(target_arch = "wasm32"))]
mod parallel;
mod picture;
mod pool;
mod prediction;
mod quant;
mod reader;
mod simd;
mod slice;
mod store;
mod stream;
mod vectors;
mod vlc;

#[cfg(not(target_arch = "wasm32"))]
pub use parallel::ParallelVideoReader;
pub use reader::VideoReader;
