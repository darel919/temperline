// SPDX-License-Identifier: AGPL-3.0-only

mod device;
mod filters;
mod image;
mod kernel;
mod pipelines;
mod readback;
mod recorder;
mod search;
mod setup;
mod wait;

pub use device::AdapterKind;
pub use image::WgpuImage;
pub use readback::WgpuPending;

use device::Gpu;
use readback::StagingPool;
use recorder::Recorder;
use search::SearchBatch;

pub struct WgpuBackend {
    gpu: Gpu,
    recorder: Recorder,
    staging: StagingPool,
    dummy: WgpuImage,
    table: WgpuImage,
    next_image: u64,
    searches: SearchBatch,
}
