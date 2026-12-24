// SPDX-License-Identifier: AGPL-3.0-only

use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLResourceOptions, MTLSize,
    MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};
use temperline_gpu::EngineError;

use crate::device::Device;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shape {
    pub format: MTLPixelFormat,
    pub width: usize,
    pub height: usize,
    pub depth: usize,
    pub storage: MTLStorageMode,
}

impl Shape {
    pub fn flat(format: MTLPixelFormat, width: usize, height: usize) -> Self {
        Self {
            format,
            width,
            height,
            depth: 1,
            storage: MTLStorageMode::Private,
        }
    }

    fn row_bytes(self) -> usize {
        let texel = match self.format {
            MTLPixelFormat::R8Unorm => 1,
            MTLPixelFormat::RG8Unorm | MTLPixelFormat::R16Unorm | MTLPixelFormat::R16Float => 2,
            MTLPixelFormat::RGBA32Float => 16,
            MTLPixelFormat::RGBA16Float => 8,
            _ => 4,
        };
        self.width * texel
    }

    pub fn shared(self) -> Self {
        Self {
            storage: MTLStorageMode::Shared,
            ..self
        }
    }
}

#[derive(Clone)]
pub(crate) struct Linear {
    buffer: Retained<ProtocolObject<dyn MTLBuffer>>,
    pitch: usize,
}

#[derive(Clone)]
pub(crate) struct Texture {
    pub raw: Retained<ProtocolObject<dyn MTLTexture>>,
    pub id: u64,
    pub shape: Shape,
    linear: Option<Linear>,
}

pub(crate) struct Textures {
    pub device: Device,
    next: u64,
}

impl Textures {
    pub fn new(device: Device) -> Self {
        Self { device, next: 0 }
    }

    pub fn adopt(
        &mut self,
        raw: Retained<ProtocolObject<dyn MTLTexture>>,
        shape: Shape,
    ) -> Texture {
        self.next += 1;
        Texture {
            raw,
            id: self.next,
            shape,
            linear: None,
        }
    }

    pub fn create(&mut self, shape: Shape) -> Result<Texture, EngineError> {
        let descriptor = MTLTextureDescriptor::new();
        if shape.depth > 1 {
            descriptor.setTextureType(MTLTextureType::Type3D);
        }
        descriptor.setPixelFormat(shape.format);
        descriptor.setUsage(MTLTextureUsage::ShaderRead | MTLTextureUsage::ShaderWrite);
        descriptor.setStorageMode(shape.storage);
        // SAFETY: the callers reject empty and oversized shapes before asking for a texture.
        unsafe {
            descriptor.setWidth(shape.width);
            descriptor.setHeight(shape.height);
            descriptor.setDepth(shape.depth);
        }
        let linear = self.linear(shape, &descriptor)?;
        let raw = match &linear {
            Some(linear) => linear.buffer.newTextureWithDescriptor_offset_bytesPerRow(
                &descriptor,
                0,
                linear.pitch,
            ),
            None => self.device.newTextureWithDescriptor(&descriptor),
        }
        .ok_or(EngineError::AllocationFailed)?;
        Ok(Texture {
            linear,
            ..self.adopt(raw, shape)
        })
    }

    fn linear(
        &self,
        shape: Shape,
        descriptor: &MTLTextureDescriptor,
    ) -> Result<Option<Linear>, EngineError> {
        if shape.storage != MTLStorageMode::Shared || shape.depth > 1 {
            return Ok(None);
        }
        let alignment = self
            .device
            .minimumLinearTextureAlignmentForPixelFormat(shape.format);
        let pitch = shape.row_bytes().next_multiple_of(alignment.max(1));
        let buffer = self
            .device
            .newBufferWithLength_options(
                pitch * shape.height,
                MTLResourceOptions::StorageModeShared,
            )
            .ok_or(EngineError::AllocationFailed)?;
        descriptor.setResourceOptions(MTLResourceOptions::StorageModeShared);
        Ok(Some(Linear { buffer, pitch }))
    }
}

struct Slot {
    texture: Texture,
    last_used: u64,
}

#[derive(Default)]
pub(crate) struct Ring {
    slots: Vec<Slot>,
}

impl Ring {
    pub fn advance(
        &mut self,
        textures: &mut Textures,
        shape: Shape,
        current: &Texture,
        latest: u64,
        completed: u64,
    ) -> Result<Texture, EngineError> {
        if let Some(slot) = self
            .slots
            .iter_mut()
            .find(|slot| slot.texture.id == current.id)
        {
            slot.last_used = latest;
        }
        let free = self.slots.iter().find(|slot| {
            slot.texture.id != current.id
                && slot.texture.shape == shape
                && slot.last_used <= completed
        });
        if let Some(slot) = free {
            return Ok(slot.texture.clone());
        }
        let texture = textures.create(shape)?;
        self.slots.push(Slot {
            texture: texture.clone(),
            last_used: 0,
        });
        Ok(texture)
    }
}

pub struct MetalImage {
    pub(crate) texture: Texture,
    pub(crate) uploads: Ring,
}

// SAFETY: Metal resources may move between threads; each image is used through one backend at a time.
unsafe impl Send for MetalImage {}

impl MetalImage {
    pub fn width(&self) -> usize {
        self.texture.shape.width
    }

    pub fn height(&self) -> usize {
        self.texture.shape.height
    }
}

impl Texture {
    pub fn write_volume(&self, texels: &[[f32; 4]]) {
        let shape = self.shape;
        let row = shape.row_bytes();
        if texels.len() != shape.width * shape.height * shape.depth {
            return;
        }
        let Some(bytes) = NonNull::new(texels.as_ptr().cast_mut()) else {
            return;
        };
        let region = MTLRegion {
            origin: MTLOrigin { x: 0, y: 0, z: 0 },
            size: MTLSize {
                width: shape.width,
                height: shape.height,
                depth: shape.depth,
            },
        };
        // SAFETY: the slice was just checked to fill the region exactly.
        unsafe {
            self.raw
                .replaceRegion_mipmapLevel_slice_withBytes_bytesPerRow_bytesPerImage(
                    region,
                    0,
                    0,
                    bytes.cast(),
                    row,
                    row * shape.height,
                );
        }
    }

    pub fn write(&self, samples: &[u8]) -> bool {
        let row = self.shape.row_bytes();
        let Some(linear) = &self.linear else {
            return false;
        };
        if samples.len() != row * self.shape.height {
            return false;
        }
        let start = linear.buffer.contents().cast::<u8>().as_ptr();
        for (index, source) in samples.chunks_exact(row).enumerate() {
            // SAFETY: row `index` lies inside the buffer, and no command in flight uses this slot.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    source.as_ptr(),
                    start.add(index * linear.pitch),
                    row,
                );
            }
        }
        true
    }

    pub fn read(&self) -> Vec<u8> {
        let row = self.shape.row_bytes();
        let Some(linear) = &self.linear else {
            return Vec::new();
        };
        let start = linear.buffer.contents().cast::<u8>().as_ptr().cast_const();
        let mut bytes = Vec::with_capacity(row * self.shape.height);
        for index in 0..self.shape.height {
            // SAFETY: row `index` lies inside the buffer and the GPU has finished writing it.
            let source =
                unsafe { std::slice::from_raw_parts(start.add(index * linear.pitch), row) };
            bytes.extend_from_slice(source);
        }
        bytes
    }
}
