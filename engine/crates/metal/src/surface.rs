// SPDX-License-Identifier: AGPL-3.0-only

use std::ptr::{self, NonNull};

use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_video::{
    CVMetalTexture, CVMetalTextureCache, CVMetalTextureGetTexture, CVPixelBuffer,
    CVPixelBufferCreate, kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey,
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
};
use objc2_metal::MTLPixelFormat;
use temperline_gpu::EngineError;

use crate::image::{Shape, Texture, Textures};

pub(crate) struct Surface {
    pub buffer: CFRetained<CVPixelBuffer>,
    pub luma: Texture,
    pub chroma: Texture,
    _views: [CFRetained<CVMetalTexture>; 2],
}

fn owned<T: objc2_core_foundation::Type>(
    status: i32,
    raw: *mut T,
) -> Result<CFRetained<T>, EngineError> {
    let found = NonNull::new(raw).filter(|_| status == 0);
    // SAFETY: a successful Core Video create call hands over one owned reference.
    found
        .map(|found| unsafe { CFRetained::from_raw(found) })
        .ok_or(EngineError::AllocationFailed)
}

pub(crate) fn texture_cache(
    textures: &Textures,
) -> Result<CFRetained<CVMetalTextureCache>, EngineError> {
    let mut raw = ptr::null_mut();
    // SAFETY: the out pointer is valid for the duration of the call.
    let status = unsafe {
        CVMetalTextureCache::create(None, None, &textures.device, None, NonNull::from(&mut raw))
    };
    owned(status, raw)
}

pub(crate) fn pixel_buffer(
    width: usize,
    height: usize,
) -> Result<CFRetained<CVPixelBuffer>, EngineError> {
    let surface = CFDictionary::<CFString, CFType>::from_slices(&[], &[]);
    // SAFETY: both keys are immutable constants exported by Core Video.
    let keys = unsafe {
        [
            kCVPixelBufferIOSurfacePropertiesKey,
            kCVPixelBufferMetalCompatibilityKey,
        ]
    };
    let attributes = CFDictionary::<CFString, CFType>::from_slices(
        &keys,
        &[surface.as_ref(), CFBoolean::new(true)],
    );
    let mut raw = ptr::null_mut();
    // SAFETY: the attributes hold the types their keys ask for, and the out pointer is valid.
    let status = unsafe {
        CVPixelBufferCreate(
            None,
            width,
            height,
            kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            Some(attributes.as_opaque()),
            NonNull::from(&mut raw),
        )
    };
    owned(status, raw)
}

fn view(
    cache: &CVMetalTextureCache,
    buffer: &CVPixelBuffer,
    shape: Shape,
    plane: usize,
) -> Result<CFRetained<CVMetalTexture>, EngineError> {
    let mut raw = ptr::null_mut();
    // SAFETY: the shape matches the plane of a buffer this module created.
    let status = unsafe {
        CVMetalTextureCache::create_texture_from_image(
            None,
            cache,
            buffer,
            None,
            shape.format,
            shape.width,
            shape.height,
            plane,
            NonNull::from(&mut raw),
        )
    };
    owned(status, raw)
}

impl Surface {
    pub fn new(
        textures: &mut Textures,
        cache: &CVMetalTextureCache,
        width: usize,
        height: usize,
    ) -> Result<Self, EngineError> {
        let buffer = pixel_buffer(width, height)?;
        let mut plane = |format, width, height, index| {
            let shape = Shape::flat(format, width, height);
            let view = view(cache, &buffer, shape, index)?;
            let raw = CVMetalTextureGetTexture(&view).ok_or(EngineError::AllocationFailed)?;
            Ok::<_, EngineError>((textures.adopt(raw, shape), view))
        };
        let (luma, luma_view) = plane(MTLPixelFormat::R8Unorm, width, height, 0)?;
        let (chroma, chroma_view) = plane(MTLPixelFormat::RG8Unorm, width / 2, height / 2, 1)?;
        Ok(Self {
            buffer,
            luma,
            chroma,
            _views: [luma_view, chroma_view],
        })
    }
}
