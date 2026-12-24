// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

mod backend;
mod commands;
mod device;
mod filters;
mod frame_processor;
mod fusion;
mod image;
mod kernel;
mod neural_worker;
mod output;
mod parameters;
mod scaling;
mod surface;
mod upscale;

pub use backend::MetalBackend;
pub use image::MetalImage;
pub use output::MetalPending;
