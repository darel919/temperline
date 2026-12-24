// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_core::{StoredMotion, analyse_motion, block_on};

use crate::analysis::TlAnalysis;
use crate::control::{TlControl, control_or_new};
use crate::recording::TlRecording;
use crate::settings::{TlClipSettings, clip_settings};
use crate::status::{Failure, TL_OK, guard};

pub struct TlMotion(pub(crate) Arc<StoredMotion>);

fn hand_out(motion: StoredMotion, out: *mut *mut TlMotion) {
    let handle = Box::into_raw(Box::new(TlMotion(Arc::new(motion))));
    // SAFETY: callers check `out` and promise it is writable.
    unsafe { out.write(handle) };
}

#[unsafe(no_mangle)]
/// # Safety
/// `recording` and `analysis` must be live, `clip` readable, `control` null or live and `out`
/// writable. Blocks until the whole recording has been measured.
pub unsafe extern "C" fn tl_motion_analyse(
    recording: *const TlRecording,
    analysis: *const TlAnalysis,
    clip: *const TlClipSettings,
    control: *const TlControl,
    out: *mut *mut TlMotion,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes live handles and readable settings, or null.
        let (recording, analysis, clip) =
            unsafe { (recording.as_ref(), analysis.as_ref(), clip.as_ref()) };
        let (Some(recording), Some(analysis), Some(clip)) = (recording, analysis, clip) else {
            return Err(Failure::invalid_argument());
        };
        if out.is_null() {
            return Err(Failure::invalid_argument());
        }
        let info = clip_settings(clip)?.applied(&analysis.0.info);
        // SAFETY: forwarded from this function's contract.
        let control = unsafe { control_or_new(control) };
        let found =
            recording.run(|recording| Ok(block_on(analyse_motion(recording, &info, &control))?))?;
        hand_out(StoredMotion::new(&info, found), out);
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `motion` must be null or live, and `buffer` null or writable for `capacity` bytes.
pub unsafe extern "C" fn tl_motion_encode(
    motion: *const TlMotion,
    buffer: *mut u8,
    capacity: usize,
) -> usize {
    let mut needed = 0;
    guard(|| {
        // SAFETY: the caller passes a live analysis or null.
        let motion = unsafe { motion.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let bytes = motion.0.encode();
        needed = bytes.len();
        if !buffer.is_null() && capacity >= needed {
            // SAFETY: the caller's buffer holds `capacity >= needed` bytes.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, needed) };
        }
        Ok(TL_OK)
    });
    needed
}

#[unsafe(no_mangle)]
/// # Safety
/// `bytes` must be readable for `length` bytes and `out` writable.
pub unsafe extern "C" fn tl_motion_decode(
    bytes: *const u8,
    length: usize,
    out: *mut *mut TlMotion,
) -> i32 {
    guard(|| {
        if bytes.is_null() || out.is_null() || isize::try_from(length).is_err() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: the caller's buffer holds `length` bytes.
        let bytes = unsafe { std::slice::from_raw_parts(bytes, length) };
        hand_out(
            StoredMotion::decode(bytes).ok_or_else(Failure::invalid_argument)?,
            out,
        );
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `motion` must be null or come from this library and not be used again.
pub unsafe extern "C" fn tl_motion_destroy(motion: *mut TlMotion) {
    guard(|| {
        if !motion.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(motion) });
        }
        Ok(TL_OK)
    });
}
