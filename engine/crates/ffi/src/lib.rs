// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

mod analysis;
mod control;
mod convert;
mod engine;
mod motion;
mod player;
mod reader;
mod recording;
mod settings;
mod source;
mod status;
#[cfg(test)]
mod tests;
mod thumbnail;

pub use analysis::*;
pub use control::*;
pub use convert::*;
pub use engine::*;
pub use motion::*;
pub use player::*;
pub use reader::*;
pub use recording::*;
pub use settings::*;
pub use source::*;
pub use status::*;
pub use thumbnail::*;

pub const TL_ABI_VERSION: u32 = 2;

#[unsafe(no_mangle)]
pub extern "C" fn tl_abi_version() -> u32 {
    TL_ABI_VERSION
}
