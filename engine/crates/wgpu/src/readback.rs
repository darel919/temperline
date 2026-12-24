// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::atomic::Ordering;

use temperline_gpu::{EngineError, StoredPlanes};
use wgpu::TextureFormat;

use crate::WgpuBackend;
use crate::device::Gpu;
use crate::image::{WgpuImage, extent};
use crate::kernel::Kernel;
use crate::recorder::parameters;
use crate::wait::Signal;

const POOLED: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    Eight,
    Ten,
    TenAsEight,
}

#[derive(Debug, Clone, Copy)]
struct PlaneLayout {
    offset: u64,
    row_bytes: usize,
    pitch: usize,
    rows: usize,
}

impl PlaneLayout {
    fn new(source: &WgpuImage, wide: bool, offset: u64) -> Self {
        let channels = if source.format() == TextureFormat::R16Float {
            1
        } else {
            2
        };
        let row_bytes = source.width * channels * if wide { 2 } else { 1 };
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        Self {
            offset,
            row_bytes,
            pitch: row_bytes.div_ceil(4).next_multiple_of(alignment / 4) * 4,
            rows: source.height,
        }
    }

    fn end(&self) -> u64 {
        self.offset + (self.pitch * self.rows) as u64
    }

    fn texels(&self) -> usize {
        self.row_bytes.div_ceil(4)
    }

    fn strip(&self, bytes: &[u8]) -> Vec<u8> {
        let mut result = Vec::with_capacity(self.row_bytes * self.rows);
        for row in bytes.chunks(self.pitch).take(self.rows) {
            result.extend_from_slice(row.get(..self.row_bytes).unwrap_or_default());
        }
        result
    }
}

pub struct WgpuPending {
    buffer: wgpu::Buffer,
    planes: [PlaneLayout; 2],
    submission: Option<wgpu::SubmissionIndex>,
    mapped: Signal,
}

#[derive(Default)]
pub(crate) struct StagingPool {
    buffers: Vec<wgpu::Buffer>,
    packed: [Option<WgpuImage>; 2],
}

impl StagingPool {
    fn buffer(&mut self, device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        if let Some(index) = self.buffers.iter().position(|buffer| buffer.size() == size) {
            return self.buffers.swap_remove(index);
        }
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn recycle(&mut self, buffer: wgpu::Buffer) {
        if self.buffers.len() < POOLED {
            self.buffers.push(buffer);
        }
    }
}

impl WgpuBackend {
    fn pack(
        &mut self,
        index: usize,
        source: &WgpuImage,
        depth: Depth,
        plane: PlaneLayout,
        buffer: &wgpu::Buffer,
    ) {
        let size = (plane.texels(), plane.rows);
        let existing = self.staging.packed[index]
            .take()
            .filter(|image| (image.width, image.height) == size);
        let packed = existing.unwrap_or_else(|| self.texture(size, TextureFormat::Rgba8Unorm));
        let (scale, maximum) = match depth {
            Depth::Eight => (255.0, 255.0),
            Depth::Ten | Depth::TenAsEight => (1020.0, 1023.0),
        };
        let channels = if source.format() == TextureFormat::R16Float {
            1.0
        } else {
            2.0
        };
        let values = parameters(&[[scale, maximum, channels, depth as u8 as f32]]);
        self.run(Kernel::Pack, &[source], &values, &[&packed]);
        self.recorder
            .encoder(&self.gpu.device)
            .copy_texture_to_buffer(
                packed.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: plane.offset,
                        bytes_per_row: Some(plane.pitch as u32),
                        rows_per_image: None,
                    },
                },
                extent(size),
            );
        self.staging.packed[index] = Some(packed);
    }

    pub(crate) fn queue_store(
        &mut self,
        luma: &WgpuImage,
        chroma: &WgpuImage,
        ten_bit: bool,
    ) -> Result<WgpuPending, EngineError> {
        self.gpu.check()?;
        let depth = match (ten_bit, self.eight_bit_output.load(Ordering::Acquire)) {
            (false, _) => Depth::Eight,
            (true, false) => Depth::Ten,
            (true, true) => Depth::TenAsEight,
        };
        let wide = depth == Depth::Ten;
        let first = PlaneLayout::new(luma, wide, 0);
        let second = PlaneLayout::new(chroma, wide, first.end());
        let buffer = self.staging.buffer(&self.gpu.device, second.end());
        self.pack(0, luma, depth, first, &buffer);
        self.pack(1, chroma, depth, second, &buffer);
        let submission = self.submit();
        let mapped = Signal::default();
        let finished = mapped.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            finished.finish(result.map_err(|_| EngineError::RenderFailed));
        });
        Ok(WgpuPending {
            buffer,
            planes: [first, second],
            submission,
            mapped,
        })
    }

    pub(crate) async fn fetch(
        &mut self,
        pending: WgpuPending,
    ) -> Result<StoredPlanes, EngineError> {
        let WgpuPending {
            buffer,
            planes,
            submission,
            mapped,
        } = pending;
        settle(&self.gpu, submission, &mapped).await?;
        mapped.await?;
        self.gpu.check()?;
        let stored = {
            let mapped = buffer
                .get_mapped_range(..)
                .map_err(|_| EngineError::RenderFailed)?;
            let [luma, chroma] = planes.map(|plane| {
                let bytes = mapped.get(plane.offset as usize..plane.end() as usize);
                plane.strip(bytes.unwrap_or_default())
            });
            StoredPlanes { luma, chroma }
        };
        buffer.unmap();
        self.staging.recycle(buffer);
        Ok(stored)
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn settle(
    gpu: &Gpu,
    submission: Option<wgpu::SubmissionIndex>,
    _signal: &Signal,
) -> Result<(), EngineError> {
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: submission,
            timeout: None,
        })
        .map(|_| ())
        .map_err(|_| EngineError::RenderFailed)
}

#[cfg(target_arch = "wasm32")]
async fn settle(
    gpu: &Gpu,
    _submission: Option<wgpu::SubmissionIndex>,
    signal: &Signal,
) -> Result<(), EngineError> {
    if gpu.kind != crate::AdapterKind::WebGl {
        return Ok(());
    }
    while !signal.is_finished() {
        gpu.device
            .poll(wgpu::PollType::Poll)
            .map_err(|_| EngineError::RenderFailed)?;
        crate::wait::next_task().await?;
    }
    Ok(())
}
