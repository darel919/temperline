// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

mod backend;
mod commands;
mod device;
mod filters;
mod fusion;
mod image;
mod kernel;
mod output;
mod parameters;
mod scaling;

pub use backend::MetalBackend;
pub use image::MetalImage;
pub use output::MetalPending;
