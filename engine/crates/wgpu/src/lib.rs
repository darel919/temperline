// SPDX-License-Identifier: AGPL-3.0-only

mod device;
mod filters;
mod image;
mod kernel;
mod pipelines;
mod readback;
mod recorder;
mod setup;
mod vectors;
mod wait;

pub use device::AdapterKind;
pub use image::WgpuImage;
pub use readback::WgpuPending;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use device::Gpu;
use readback::StagingPool;
use recorder::Recorder;

pub struct WgpuBackend {
    gpu: Gpu,
    recorder: Recorder,
    staging: StagingPool,
    dummy: WgpuImage,
    table: WgpuImage,
    next_image: u64,
    eight_bit_output: Arc<AtomicBool>,
}
