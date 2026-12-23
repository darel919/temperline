// SPDX-License-Identifier: AGPL-3.0-only

use std::ptr::{self, NonNull};

use objc2_core_foundation::CFRetained;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane,
    CVPixelBufferGetHeightOfPlane, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferPool, CVPixelBufferUnlockBaseAddress,
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
    kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
};
use objc2_video_toolbox::VTCompressionSession;
use temperline_model::{EncodeConfig, EncodeError, OutputFrame, VideoCodec};

use super::{check, failure};

const MAX_DIMENSION: usize = 8192;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) width: i32,
    pub(super) height: i32,
    ten_bit: bool,
}

impl Layout {
    pub(super) fn new(config: &EncodeConfig) -> Result<Self, EncodeError> {
        let size = config.size;
        let valid = |side: usize| (2..=MAX_DIMENSION).contains(&side) && side.is_multiple_of(2);
        if !valid(size.width) || !valid(size.height) {
            return Err(failure("frame size must be even and at most 8192"));
        }
        if config.ten_bit && config.codec == VideoCodec::H264 {
            return Err(failure("H.264 output is 8-bit only"));
        }
        if !(0.0..=1.0).contains(&config.quality) {
            return Err(failure("quality must be between 0 and 1"));
        }
        Ok(Self {
            width: size.width as i32,
            height: size.height as i32,
            ten_bit: config.ten_bit,
        })
    }

    pub(super) fn pixel_format(self) -> u32 {
        if self.ten_bit {
            kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange
        } else {
            kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        }
    }

    fn row_bytes(self) -> usize {
        self.width as usize * if self.ten_bit { 2 } else { 1 }
    }

    fn matches(self, frame: &OutputFrame) -> bool {
        let luma = self.row_bytes() * self.height as usize;
        frame.size.width == self.width as usize
            && frame.size.height == self.height as usize
            && frame.ten_bit == self.ten_bit
            && frame.luma.len() == luma
            && frame.chroma.len() == luma / 2
    }
}

pub(super) fn fill(
    session: &VTCompressionSession,
    layout: Layout,
    frame: &OutputFrame,
) -> Result<CFRetained<CVPixelBuffer>, EncodeError> {
    if !layout.matches(frame) {
        return Err(failure("frame does not match the configured format"));
    }
    // SAFETY: the session is valid.
    let pool = unsafe { session.pixel_buffer_pool() }.ok_or_else(|| failure("no buffer pool"))?;
    let buffer = take(&pool)?;
    // SAFETY: the buffer is valid and unlocked below before anything else uses it.
    let status = unsafe { CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags(0)) };
    check(status, "locking a pixel buffer")?;
    let copied = copy_plane(
        &buffer,
        0,
        &frame.luma,
        layout.row_bytes(),
        layout.height as usize,
    )
    .and_then(|()| {
        copy_plane(
            &buffer,
            1,
            &frame.chroma,
            layout.row_bytes(),
            layout.height as usize / 2,
        )
    });
    // SAFETY: balances the successful lock above.
    let status = unsafe { CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags(0)) };
    copied?;
    check(status, "unlocking a pixel buffer")?;
    Ok(buffer)
}

fn take(pool: &CVPixelBufferPool) -> Result<CFRetained<CVPixelBuffer>, EncodeError> {
    let mut buffer: *mut CVPixelBuffer = ptr::null_mut();
    // SAFETY: the out pointer is valid for one buffer reference.
    let status =
        unsafe { CVPixelBufferPool::create_pixel_buffer(None, pool, NonNull::from(&mut buffer)) };
    check(status, "allocating a pixel buffer")?;
    let buffer = NonNull::new(buffer).ok_or_else(|| failure("no pixel buffer"))?;
    // SAFETY: a successful create returns one owned reference.
    Ok(unsafe { CFRetained::from_raw(buffer) })
}

fn copy_plane(
    buffer: &CVPixelBuffer,
    plane: usize,
    source: &[u8],
    row_bytes: usize,
    rows: usize,
) -> Result<(), EncodeError> {
    let base = CVPixelBufferGetBaseAddressOfPlane(buffer, plane).cast::<u8>();
    let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane);
    let fits = !base.is_null()
        && stride >= row_bytes
        && CVPixelBufferGetHeightOfPlane(buffer, plane) >= rows;
    if !fits {
        return Err(failure("pixel buffer plane is smaller than the frame"));
    }
    for (row, line) in source.chunks_exact(row_bytes).take(rows).enumerate() {
        // SAFETY: the locked plane holds at least `rows` rows of `stride >= row_bytes` bytes.
        unsafe { ptr::copy_nonoverlapping(line.as_ptr(), base.add(row * stride), row_bytes) };
    }
    Ok(())
}
