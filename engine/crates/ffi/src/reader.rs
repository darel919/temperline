// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::c_void;

use temperline_model::{FrameSource, Plane, VideoFrame};
use temperline_mpeg::video::{ParallelVideoReader, VideoReader};

use crate::source::{Source, TlReadAt, TlRelease, TlSource, adopt};
use crate::status::{Failure, TL_END, TL_OK, TL_READ_FAILED, guard};

pub struct TlVideoReader {
    source: Box<dyn FrameSource>,
    frame: Option<VideoFrame>,
    watched: Source,
    failed: Option<String>,
}

fn checked<T>(
    watched: &Source,
    failed: &mut Option<String>,
    result: Result<T, temperline_model::MediaError>,
) -> Result<T, Failure> {
    if failed.is_none() {
        *failed = watched.take_failure();
    }
    match failed {
        Some(message) => Err(Failure::new(TL_READ_FAILED, message.clone())),
        None => Ok(result?),
    }
}

#[repr(C)]
pub struct TlVideoInfo {
    pub width: usize,
    pub height: usize,
    pub chroma_width: usize,
    pub chroma_height: usize,
    pub time_numerator: i64,
    pub time_denominator: i64,
    pub top_field_first: bool,
    pub repeat_first_field: bool,
    pub is_progressive: bool,
    pub is_damaged: bool,
}

#[unsafe(no_mangle)]
/// # Safety
/// `read` and `release` must accept `context` from any thread, and `out` must be writable.
/// Ownership of `context` passes to this call, which releases it even when it fails.
pub unsafe extern "C" fn tl_video_open(
    context: *mut c_void,
    length: u64,
    read: TlReadAt,
    release: TlRelease,
    position: u64,
    has_origin: bool,
    origin: i64,
    out: *mut *mut TlVideoReader,
) -> i32 {
    guard(|| {
        let watched = adopt(TlSource {
            context,
            length,
            read,
            release,
        });
        if read.is_none() || out.is_null() {
            return Err(Failure::invalid_argument());
        }
        let origin = has_origin.then_some(origin);
        let shared = watched.clone();
        let opened = if position == 0 {
            let threads = std::thread::available_parallelism().map_or(1, usize::from);
            ParallelVideoReader::starting_at(shared, 0, origin, threads)
                .map(|reader| Box::new(reader) as Box<dyn FrameSource>)
        } else {
            VideoReader::starting_at(shared, position, origin)
                .map(|reader| Box::new(reader) as Box<dyn FrameSource>)
        };
        let mut failed = None;
        let source = checked(&watched, &mut failed, opened)?;
        let reader = Box::new(TlVideoReader {
            source,
            frame: None,
            watched,
            failed,
        });
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(Box::into_raw(reader)) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `reader` must come from `tl_video_open` and `info` must be writable.
pub unsafe extern "C" fn tl_video_next(reader: *mut TlVideoReader, info: *mut TlVideoInfo) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live reader that no other call is using.
        let reader = unsafe { reader.as_mut() }.ok_or_else(Failure::invalid_argument)?;
        if info.is_null() {
            return Err(Failure::invalid_argument());
        }
        reader.frame = None;
        let next = reader.source.next_frame();
        reader.frame = checked(&reader.watched, &mut reader.failed, next)?;
        let Some(frame) = &reader.frame else {
            return Ok(TL_END);
        };
        let described = TlVideoInfo {
            width: frame.luma.width,
            height: frame.luma.height,
            chroma_width: frame.cb.width,
            chroma_height: frame.cb.height,
            time_numerator: frame.presentation_time.numerator(),
            time_denominator: frame.presentation_time.denominator(),
            top_field_first: frame.top_field_first,
            repeat_first_field: frame.repeat_first_field,
            is_progressive: frame.is_progressive,
            is_damaged: frame.is_damaged,
        };
        // SAFETY: `info` was checked and the caller promises it is writable.
        unsafe { info.write(described) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `reader` must come from `tl_video_open`; each pointer must be writable for its length.
pub unsafe extern "C" fn tl_video_copy(
    reader: *const TlVideoReader,
    luma: *mut u8,
    luma_length: usize,
    cb: *mut u8,
    cr: *mut u8,
    chroma_length: usize,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live reader that no other call is using.
        let reader = unsafe { reader.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let frame = reader
            .frame
            .as_ref()
            .ok_or_else(Failure::invalid_argument)?;
        let planes: [(&Plane, *mut u8, usize); 3] = [
            (&frame.luma, luma, luma_length),
            (&frame.cb, cb, chroma_length),
            (&frame.cr, cr, chroma_length),
        ];
        for (plane, target, length) in planes {
            if target.is_null() || length != plane.samples.len() {
                return Err(Failure::invalid_argument());
            }
            // SAFETY: the caller's buffer holds `length` bytes, equal to the plane's size.
            unsafe { std::ptr::copy_nonoverlapping(plane.samples.as_ptr(), target, length) };
        }
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `reader` must be null or come from `tl_video_open` and not be used again.
pub unsafe extern "C" fn tl_video_close(reader: *mut TlVideoReader) {
    guard(|| {
        if !reader.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(reader) });
        }
        Ok(TL_OK)
    });
}
