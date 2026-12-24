// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::{CStr, c_char, c_void};

use temperline_analysis::output_size;
use temperline_colour::{ChangeKind, SceneHints, Vec2};
use temperline_core::{ClipAnalysis, analyse, block_on};
use temperline_model::VideoFrame;

use crate::control::{TlControl, control_or_new};
use crate::engine::TlFrameInput;
use crate::recording::{TlClipInfo, TlRecording, described};
use crate::settings::{TlClipSettings, TlOutputSettings, clip_settings, output_settings};
use crate::status::{Failure, TL_OK, guard};

pub const TL_CHANGE_BLACKS: u32 = 0;
pub const TL_CHANGE_HIGHLIGHTS: u32 = 1;
pub const TL_CHANGE_SHADOWS: u32 = 2;
pub const TL_CHANGE_CONTRAST: u32 = 3;
pub const TL_CHANGE_COLOUR: u32 = 4;
pub const TL_CHANGE_WARMTH: u32 = 5;
pub const TL_CHANGE_GREEN_TINT: u32 = 6;
pub const TL_CHANGE_MAGENTA_TINT: u32 = 7;
pub const TL_CHANGES_MAXIMUM: usize = 8;

pub struct TlAnalysis(pub(crate) ClipAnalysis);

#[derive(Default)]
pub struct TlSceneHints {
    labels: Vec<String>,
    face_count: usize,
    skin_tint: Option<Vec2>,
}

pub type TlSceneHintProvider =
    Option<unsafe extern "C" fn(*mut c_void, *const TlFrameInput, usize, *mut TlSceneHints)>;

#[repr(C)]
pub struct TlColourChange {
    pub kind: u32,
    pub percent: f64,
}

#[unsafe(no_mangle)]
/// # Safety
/// `hints` must be the pointer passed to the running provider and `label` a C string.
pub unsafe extern "C" fn tl_scene_hints_add_label(
    hints: *mut TlSceneHints,
    label: *const c_char,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes the live hints of the running provider or null.
        let hints = unsafe { hints.as_mut() }.ok_or_else(Failure::invalid_argument)?;
        if label.is_null() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: the caller passes a terminated string.
        let label = unsafe { CStr::from_ptr(label) };
        hints.labels.push(label.to_string_lossy().into_owned());
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `hints` must be the pointer passed to the running provider.
pub unsafe extern "C" fn tl_scene_hints_set_faces(
    hints: *mut TlSceneHints,
    face_count: usize,
    has_skin_tint: bool,
    skin_cb: f32,
    skin_cr: f32,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes the live hints of the running provider or null.
        let hints = unsafe { hints.as_mut() }.ok_or_else(Failure::invalid_argument)?;
        if has_skin_tint && !(skin_cb.is_finite() && skin_cr.is_finite()) {
            return Err(Failure::invalid_argument());
        }
        hints.face_count = face_count;
        hints.skin_tint = has_skin_tint.then(|| Vec2::new(skin_cb, skin_cr));
        Ok(TL_OK)
    })
}

fn borrowed(frame: &VideoFrame) -> TlFrameInput {
    TlFrameInput {
        luma: frame.luma.samples.as_ptr(),
        cb: frame.cb.samples.as_ptr(),
        cr: frame.cr.samples.as_ptr(),
        width: frame.luma.width,
        height: frame.luma.height,
        time_numerator: frame.presentation_time.numerator(),
        time_denominator: frame.presentation_time.denominator(),
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `recording` must be live, `control` null or live, `out` writable, and `context` must suit
/// `provider`, which is called on this thread before this function returns.
pub unsafe extern "C" fn tl_analyse(
    recording: *const TlRecording,
    control: *const TlControl,
    context: *mut c_void,
    provider: TlSceneHintProvider,
    out: *mut *mut TlAnalysis,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live recording or null.
        let recording = unsafe { recording.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        if out.is_null() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: forwarded from this function's contract.
        let control = unsafe { control_or_new(control) };
        let mut hints = |frames: &[VideoFrame]| {
            let Some(provider) = provider else {
                return SceneHints::default();
            };
            let inputs: Vec<TlFrameInput> = frames.iter().map(borrowed).collect();
            let mut found = TlSceneHints::default();
            // SAFETY: the inputs borrow planes that outlive the call.
            unsafe { provider(context, inputs.as_ptr(), inputs.len(), &mut found) };
            let mut hints = SceneHints::from_labels(&found.labels, found.face_count);
            hints.skin_tint = found.skin_tint;
            hints
        };
        let analysis =
            recording.run(|recording| Ok(block_on(analyse(recording, &mut hints, &control))?))?;
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(Box::into_raw(Box::new(TlAnalysis(analysis)))) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `analysis` must be null or live, and `buffer` null or writable for `capacity` bytes.
pub unsafe extern "C" fn tl_analysis_encode(
    analysis: *const TlAnalysis,
    buffer: *mut u8,
    capacity: usize,
) -> usize {
    let mut needed = 0;
    guard(|| {
        // SAFETY: the caller passes a live analysis or null.
        let analysis = unsafe { analysis.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let bytes = analysis.0.encode();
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
pub unsafe extern "C" fn tl_analysis_decode(
    bytes: *const u8,
    length: usize,
    out: *mut *mut TlAnalysis,
) -> i32 {
    guard(|| {
        if bytes.is_null() || out.is_null() || isize::try_from(length).is_err() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: the caller's buffer holds `length` bytes.
        let bytes = unsafe { std::slice::from_raw_parts(bytes, length) };
        let analysis = ClipAnalysis::decode(bytes).ok_or_else(Failure::invalid_argument)?;
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(Box::into_raw(Box::new(TlAnalysis(analysis)))) };
        Ok(TL_OK)
    })
}

fn with_analysis(
    analysis: *const TlAnalysis,
    work: impl FnOnce(&ClipAnalysis) -> Result<(), Failure>,
) -> i32 {
    guard(|| {
        // SAFETY: callers pass a live analysis or null.
        let analysis = unsafe { analysis.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        work(&analysis.0).map(|()| TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `analysis` must be live, and `info` and `confidence` writable.
pub unsafe extern "C" fn tl_analysis_info(
    analysis: *const TlAnalysis,
    info: *mut TlClipInfo,
    confidence: *mut f64,
) -> i32 {
    with_analysis(analysis, |analysis| {
        if info.is_null() || confidence.is_null() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: both pointers were checked and the caller promises they are writable.
        unsafe {
            info.write(described(&analysis.info));
            confidence.write(analysis.field_order_confidence);
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `analysis` must be null or live.
pub unsafe extern "C" fn tl_analysis_reason(analysis: *const TlAnalysis) -> u32 {
    let mut bits = 0;
    with_analysis(analysis, |analysis| {
        bits = analysis.colour.reason().bits();
        Ok(())
    });
    bits
}

#[unsafe(no_mangle)]
/// # Safety
/// `analysis` must be null or live, and `changes` writable for `capacity` entries.
pub unsafe extern "C" fn tl_analysis_changes(
    analysis: *const TlAnalysis,
    seconds: f64,
    amount: f64,
    changes: *mut TlColourChange,
    capacity: usize,
) -> usize {
    let mut written = 0;
    with_analysis(analysis, |analysis| {
        if changes.is_null() || !seconds.is_finite() || !amount.is_finite() {
            return Err(Failure::invalid_argument());
        }
        let found = analysis.colour.values_at(seconds).changes(amount);
        for change in found.into_iter().take(capacity) {
            let kind = match change.kind {
                ChangeKind::Blacks => TL_CHANGE_BLACKS,
                ChangeKind::Highlights => TL_CHANGE_HIGHLIGHTS,
                ChangeKind::Shadows => TL_CHANGE_SHADOWS,
                ChangeKind::Contrast => TL_CHANGE_CONTRAST,
                ChangeKind::Colour => TL_CHANGE_COLOUR,
                ChangeKind::Warmth => TL_CHANGE_WARMTH,
                ChangeKind::GreenTint => TL_CHANGE_GREEN_TINT,
                ChangeKind::MagentaTint => TL_CHANGE_MAGENTA_TINT,
            };
            let entry = TlColourChange {
                kind,
                percent: change.percent,
            };
            // SAFETY: `written < capacity` entries fit in the caller's buffer.
            unsafe { changes.add(written).write(entry) };
            written += 1;
        }
        Ok(())
    });
    written
}

#[unsafe(no_mangle)]
/// # Safety
/// `analysis`, `clip` and `output` must be readable, and `width` and `height` writable.
pub unsafe extern "C" fn tl_output_size(
    analysis: *const TlAnalysis,
    clip: *const TlClipSettings,
    output: *const TlOutputSettings,
    width: *mut usize,
    height: *mut usize,
) -> i32 {
    with_analysis(analysis, |analysis| {
        // SAFETY: the caller passes readable settings or null.
        let (clip, output) = unsafe { (clip.as_ref(), output.as_ref()) };
        let (Some(clip), Some(output)) = (clip, output) else {
            return Err(Failure::invalid_argument());
        };
        if width.is_null() || height.is_null() {
            return Err(Failure::invalid_argument());
        }
        let info = clip_settings(clip)?.applied(&analysis.info);
        let size = output_size(info.raster, info.shape, output_settings(output)?.size);
        // SAFETY: both pointers were checked and the caller promises they are writable.
        unsafe {
            width.write(size.width);
            height.write(size.height);
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `analysis` must be null or come from this library and not be used again.
pub unsafe extern "C" fn tl_analysis_destroy(analysis: *mut TlAnalysis) {
    guard(|| {
        if !analysis.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(analysis) });
        }
        Ok(TL_OK)
    });
}
