// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use crate::device::Gpu;
use crate::image::WgpuImage;
use crate::kernel::Kernel;
use crate::pipelines::{Formats, PARAMETER_BYTES, Pipelines};

const SLOT: usize = 256;
const SLOTS: usize = 512;
const CACHED_GROUPS: usize = 4096;

pub(crate) type Parameters = [[f32; 4]; 8];

pub(crate) fn parameters(values: &[[f32; 4]]) -> Parameters {
    let mut result = [[0.0; 4]; 8];
    for (slot, value) in result.iter_mut().zip(values) {
        *slot = *value;
    }
    result
}

pub(crate) struct Recorder {
    pipelines: Pipelines,
    groups: HashMap<(Kernel, Vec<u64>), wgpu::BindGroup>,
    uniforms: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    staged: Vec<u8>,
    encoder: Option<wgpu::CommandEncoder>,
}

fn uniform_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let binding = wgpu::BufferBinding {
        buffer,
        offset: 0,
        size: wgpu::BufferSize::new(PARAMETER_BYTES),
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(binding),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

impl Recorder {
    pub fn new(device: &wgpu::Device) -> Self {
        let pipelines = Pipelines::new(device);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (SLOT * SLOTS) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            uniform_group: uniform_group(device, &pipelines.parameters, &uniforms),
            pipelines,
            groups: HashMap::new(),
            uniforms,
            staged: Vec::with_capacity(SLOT * SLOTS),
            encoder: None,
        }
    }

    pub fn encoder(&mut self, device: &wgpu::Device) -> &mut wgpu::CommandEncoder {
        self.encoder
            .get_or_insert_with(|| device.create_command_encoder(&Default::default()))
    }

    pub fn flush(&mut self, gpu: &Gpu) -> Option<wgpu::SubmissionIndex> {
        let encoder = self.encoder.take()?;
        if !self.staged.is_empty() {
            gpu.queue.write_buffer(&self.uniforms, 0, &self.staged);
            self.staged.clear();
        }
        gpu.queue.submit([encoder.finish()])
    }

    fn stage(&mut self, values: &Parameters) -> u32 {
        let offset = self.staged.len();
        for value in values.iter().flatten() {
            self.staged.extend_from_slice(&value.to_le_bytes());
        }
        self.staged.resize(offset + SLOT, 0);
        offset as u32
    }

    fn prepare_group(
        &mut self,
        gpu: &Gpu,
        key: &(Kernel, Vec<u64>),
        inputs: &[&WgpuImage],
        formats: Formats,
    ) {
        if self.groups.len() >= CACHED_GROUPS {
            self.groups.clear();
        }
        let layout = &self.pipelines.get(&gpu.device, key.0, formats).textures;
        self.groups.entry(key.clone()).or_insert_with(|| {
            let entries: Vec<_> = inputs
                .iter()
                .zip(0..)
                .map(|(image, binding)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(&image.view),
                })
                .collect();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &entries,
            })
        });
    }

    pub fn run(
        &mut self,
        gpu: &Gpu,
        kernel: Kernel,
        inputs: &[&WgpuImage],
        values: &Parameters,
        targets: &[&WgpuImage],
    ) {
        if self.staged.len() + SLOT > SLOT * SLOTS {
            self.flush(gpu);
        }
        let formats = std::array::from_fn(|i| targets.get(i).map(|target| target.format()));
        let key: (Kernel, Vec<u64>) = (kernel, inputs.iter().map(|image| image.id).collect());
        let offset = self.stage(values);
        self.prepare_group(gpu, &key, inputs, formats);
        let attachments: Vec<_> = targets.iter().map(|target| attachment(target)).collect();
        let pipeline = self.pipelines.get(&gpu.device, kernel, formats);
        let Some(group) = self.groups.get(&key) else {
            return;
        };
        let encoder = self
            .encoder
            .get_or_insert_with(|| gpu.device.create_command_encoder(&Default::default()));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &attachments,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_bind_group(1, &self.uniform_group, &[offset]);
        pass.draw(0..3, 0..1);
    }
}

fn attachment(target: &WgpuImage) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view: &target.view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
    })
}
