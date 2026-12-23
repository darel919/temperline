// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

mod engine;
mod reader;
mod source;
mod status;
#[cfg(test)]
mod tests;

pub use engine::*;
pub use reader::*;
pub use source::*;
pub use status::*;

pub const TL_ABI_VERSION: u32 = 1;

#[unsafe(no_mangle)]
pub extern "C" fn tl_abi_version() -> u32 {
    TL_ABI_VERSION
}
