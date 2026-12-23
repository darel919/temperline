// SPDX-License-Identifier: AGPL-3.0-only

use wgpu::{Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages};

use temperline_gpu::Channels;

#[derive(Clone)]
pub struct WgpuImage {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    pub(crate) id: u64,
    pub(crate) width: usize,
    pub(crate) height: usize,
}

pub(crate) fn float_format(channels: Channels) -> TextureFormat {
    match channels {
        Channels::One => TextureFormat::R16Float,
        Channels::Two => TextureFormat::Rg16Float,
        Channels::Four => TextureFormat::Rgba16Float,
    }
}

impl WgpuImage {
    pub(crate) fn new(
        device: &wgpu::Device,
        id: u64,
        size: (usize, usize),
        format: TextureFormat,
    ) -> Self {
        let mut usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        if !matches!(format, TextureFormat::R8Unorm | TextureFormat::Rgba32Float) {
            usage |= TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
        }
        let texture = device.create_texture(&TextureDescriptor {
            label: None,
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            id,
            width: size.0,
            height: size.1,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub(crate) fn format(&self) -> TextureFormat {
        self.texture.format()
    }

    pub(crate) fn write(&self, queue: &wgpu::Queue, bytes: &[u8], bytes_per_texel: usize) {
        queue.write_texture(
            self.texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((self.width * bytes_per_texel) as u32),
                rows_per_image: None,
            },
            extent((self.width, self.height)),
        );
    }
}

pub(crate) fn extent((width, height): (usize, usize)) -> Extent3d {
    Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    }
}
