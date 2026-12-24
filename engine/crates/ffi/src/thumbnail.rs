// SPDX-License-Identifier: AGPL-3.0-only

use temperline_core::thumbnail;

use crate::recording::TlRecording;
use crate::status::{Failure, TL_OK, guard};

#[unsafe(no_mangle)]
/// # Safety
/// `recording` must be live, `rgba` writable for `capacity` bytes, `width` and `height` writable.
pub unsafe extern "C" fn tl_thumbnail(
    recording: *const TlRecording,
    maximum_width: usize,
    rgba: *mut u8,
    capacity: usize,
    width: *mut usize,
    height: *mut usize,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live recording or null.
        let recording = unsafe { recording.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        if rgba.is_null() || width.is_null() || height.is_null() || maximum_width == 0 {
            return Err(Failure::invalid_argument());
        }
        let made = recording.run(|recording| Ok(thumbnail(recording, maximum_width)?))?;
        if made.rgba.len() > capacity {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: the pointers were checked and `rgba` holds `capacity >= len` bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(made.rgba.as_ptr(), rgba, made.rgba.len());
            width.write(made.width);
            height.write(made.height);
        }
        Ok(TL_OK)
    })
}
