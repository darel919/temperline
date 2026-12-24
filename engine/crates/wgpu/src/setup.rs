// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use temperline_colour::ColourTable;
use temperline_gpu::{EngineError, FilterBackend};
use wgpu::TextureFormat;

use crate::device::Gpu;
use crate::image::WgpuImage;
use crate::kernel::Kernel;
use crate::readback::StagingPool;
use crate::recorder::{Parameters, Recorder};
use crate::{AdapterKind, WgpuBackend};

const TABLE_SIZE: usize = 33;

impl WgpuBackend {
    pub async fn new() -> Result<Self, EngineError> {
        Ok(Self::with(Gpu::request().await?))
    }

    pub fn from_device(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        Self::with(Gpu::new(device, queue))
    }

    pub fn narrow_to_eight_bit_when(&mut self, wanted: Arc<AtomicBool>) {
        self.eight_bit_output = wanted;
    }

    pub fn adapter_name(&self) -> &str {
        &self.gpu.name
    }

    pub fn kind(&self) -> AdapterKind {
        self.gpu.kind
    }

    fn with(gpu: Gpu) -> Self {
        let dummy = WgpuImage::new(&gpu.device, 0, (1, 1), TextureFormat::R8Unorm);
        let size = (TABLE_SIZE, TABLE_SIZE * TABLE_SIZE);
        let table = WgpuImage::new(&gpu.device, 1, size, TextureFormat::Rgba32Float);
        let mut backend = Self {
            recorder: Recorder::new(&gpu.device),
            staging: StagingPool::default(),
            dummy,
            table,
            next_image: 2,
            eight_bit_output: Arc::default(),
            gpu,
        };
        backend.set_colour_table(&ColourTable::identity());
        backend
    }

    pub(crate) fn texture(&mut self, size: (usize, usize), format: TextureFormat) -> WgpuImage {
        let id = self.next_image;
        self.next_image += 1;
        WgpuImage::new(&self.gpu.device, id, size, format)
    }

    pub(crate) fn run(
        &mut self,
        kernel: Kernel,
        inputs: &[&WgpuImage],
        values: &Parameters,
        targets: &[&WgpuImage],
    ) {
        self.recorder
            .run(&self.gpu, kernel, inputs, values, targets);
    }

    pub(crate) fn submit(&mut self) -> Option<wgpu::SubmissionIndex> {
        self.recorder.flush(&self.gpu)
    }
}
