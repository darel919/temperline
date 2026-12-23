// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use wgpu::{BindGroupLayoutEntry, BindingType, ShaderStages, TextureFormat};

use crate::kernel::Kernel;

pub(crate) const PARAMETER_BYTES: u64 = 128;

pub(crate) type Formats = [Option<TextureFormat>; 4];

pub(crate) struct Pipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub textures: wgpu::BindGroupLayout,
}

pub(crate) struct Pipelines {
    cache: HashMap<(Kernel, Formats), Pipeline>,
    pub parameters: wgpu::BindGroupLayout,
}

fn entry(binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

fn parameter_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let uniform = BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: true,
        min_binding_size: wgpu::BufferSize::new(PARAMETER_BYTES),
    };
    let sampler = BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[entry(0, uniform), entry(1, sampler)],
    })
}

fn texture_layout(device: &wgpu::Device, kernel: Kernel) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = (0..kernel.source().inputs)
        .map(|binding| {
            let filterable = !kernel.loads_unfiltered(binding);
            let texture = BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            };
            entry(binding as u32, texture)
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &entries,
    })
}

impl Pipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            cache: HashMap::new(),
            parameters: parameter_layout(device),
        }
    }

    pub fn get(&mut self, device: &wgpu::Device, kernel: Kernel, formats: Formats) -> &Pipeline {
        let parameters = &self.parameters;
        self.cache
            .entry((kernel, formats))
            .or_insert_with(|| build(device, parameters, kernel, formats))
    }
}

fn build(
    device: &wgpu::Device,
    parameters: &wgpu::BindGroupLayout,
    kernel: Kernel,
    formats: Formats,
) -> Pipeline {
    let source = kernel.source();
    let textures = texture_layout(device, kernel);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&textures), Some(parameters)],
        immediate_size: 0,
    });
    let descriptor = wgpu::ShaderModuleDescriptor {
        label: Some(source.entry),
        source: wgpu::ShaderSource::Wgsl(source.text.into()),
    };
    let module = unsafe {
        device.create_shader_module_trusted(descriptor, wgpu::ShaderRuntimeChecks::unchecked())
    };
    let targets: Vec<_> = formats
        .iter()
        .flatten()
        .map(|&format| Some(wgpu::ColorTargetState::from(format)))
        .collect();
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(source.entry),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("full"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(source.entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    Pipeline { pipeline, textures }
}
