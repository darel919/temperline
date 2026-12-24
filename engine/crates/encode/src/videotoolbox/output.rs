// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard, PoisonError};

use objc2_core_foundation::{CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_media::{
    CMSampleBuffer, CMTime, CMTimeFlags,
    kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms, kCMSampleAttachmentKey_NotSync,
};
use objc2_video_toolbox::VTEncodeInfoFlags;
use temperline_model::{EncodeError, EncodedSample, Rational};

use super::{check, failure};

#[derive(Default)]
struct State {
    samples: Vec<EncodedSample>,
    configuration: Option<Vec<u8>>,
    error: Option<EncodeError>,
    pending: usize,
}

#[derive(Default)]
pub(super) struct Shared(Mutex<State>);

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn began(&self) {
        self.state().pending += 1;
    }

    pub(super) fn abandoned(&self) {
        let mut state = self.state();
        state.pending = state.pending.saturating_sub(1);
    }

    pub(super) fn pending(&self) -> usize {
        self.state().pending
    }

    pub(super) fn drain(&self) -> Result<Vec<EncodedSample>, EncodeError> {
        let mut state = self.state();
        match &state.error {
            Some(error) => Err(error.clone()),
            None => Ok(std::mem::take(&mut state.samples)),
        }
    }

    pub(super) fn configuration(&self) -> Option<Vec<u8>> {
        self.state().configuration.clone()
    }

    fn deliver(&self, result: Result<(EncodedSample, Option<Vec<u8>>), EncodeError>) {
        let mut state = self.state();
        state.pending = state.pending.saturating_sub(1);
        match result {
            Ok((sample, configuration)) => {
                state.samples.push(sample);
                if state.configuration.is_none() {
                    state.configuration = configuration;
                }
            }
            Err(error) => {
                state.error.get_or_insert(error);
            }
        }
    }
}

pub(super) unsafe extern "C-unwind" fn receive(
    context: *mut c_void,
    _frame: *mut c_void,
    status: i32,
    flags: VTEncodeInfoFlags,
    sample: *mut CMSampleBuffer,
) {
    // SAFETY: the context is the `Shared` that the session keeps alive until invalidation.
    let Some(shared) = (unsafe { context.cast::<Shared>().as_ref() }) else {
        return;
    };
    // SAFETY: VideoToolbox passes either null or a sample buffer valid for this call.
    let sample = unsafe { sample.as_ref() };
    let result = check(status, "compressing a frame").and_then(|()| match sample {
        Some(sample) if !flags.contains(VTEncodeInfoFlags::FrameDropped) => read(sample),
        _ => Err(failure("the encoder dropped a frame")),
    });
    shared.deliver(result);
}

fn read(sample: &CMSampleBuffer) -> Result<(EncodedSample, Option<Vec<u8>>), EncodeError> {
    // SAFETY: the sample buffer is valid for the duration of the callback.
    let (count, presentation, decode, duration) = unsafe {
        (
            sample.num_samples(),
            sample.presentation_time_stamp(),
            sample.decode_time_stamp(),
            sample.duration(),
        )
    };
    if count != 1 {
        return Err(failure("expected one frame per sample buffer"));
    }
    let presentation = rational(presentation).ok_or_else(|| failure("sample has no timestamp"))?;
    let encoded = EncodedSample {
        data: bytes(sample)?,
        presentation,
        decode: rational(decode).unwrap_or(presentation),
        duration: rational(duration).ok_or_else(|| failure("sample has no duration"))?,
        keyframe: is_keyframe(sample),
    };
    Ok((encoded, configuration(sample)))
}

fn rational(time: CMTime) -> Option<Rational> {
    let (value, timescale, flags) = (time.value, time.timescale, time.flags);
    (flags.contains(CMTimeFlags::Valid) && timescale > 0)
        .then(|| Rational::new(value, i64::from(timescale)))
}

fn bytes(sample: &CMSampleBuffer) -> Result<Vec<u8>, EncodeError> {
    // SAFETY: the sample buffer is valid for the duration of the callback.
    let block = unsafe { sample.data_buffer() }.ok_or_else(|| failure("sample has no data"))?;
    // SAFETY: the block buffer is retained above.
    let length = unsafe { block.data_length() };
    let mut data = vec![0; length];
    let destination = NonNull::new(data.as_mut_ptr().cast::<c_void>())
        .filter(|_| length > 0)
        .ok_or_else(|| failure("sample is empty"))?;
    // SAFETY: the destination holds exactly `length` writable bytes.
    let status = unsafe { block.copy_data_bytes(0, length, destination) };
    check(status, "copying a sample")?;
    Ok(data)
}

fn is_keyframe(sample: &CMSampleBuffer) -> bool {
    // SAFETY: the sample buffer is valid and the array is only read.
    let Some(attachments) = (unsafe { sample.sample_attachments_array(false) }) else {
        return true;
    };
    // SAFETY: CoreMedia documents this array as holding dictionaries with CFString keys.
    let attachments = unsafe { attachments.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    // SAFETY: an immutable CFString constant exported by CoreMedia.
    let key = unsafe { kCMSampleAttachmentKey_NotSync };
    attachments
        .get(0)
        .and_then(|first| first.get(key))
        .and_then(|value| value.downcast::<CFBoolean>().ok())
        .is_none_or(|not_sync| !not_sync.as_bool())
}

fn configuration(sample: &CMSampleBuffer) -> Option<Vec<u8>> {
    // SAFETY: the sample buffer is valid, and the key is an immutable constant.
    let atoms = unsafe {
        sample
            .format_description()?
            .extension(kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms)?
    };
    let atoms: CFRetained<CFDictionary> = atoms.downcast().ok()?;
    // SAFETY: the atoms dictionary maps four-character CFStrings to CF values.
    let atoms = unsafe { atoms.cast_unchecked::<CFString, CFType>() };
    ["hvcC", "avcC"]
        .iter()
        .find_map(|name| atoms.get(&CFString::from_static_str(name)))
        .and_then(|record| record.downcast::<CFData>().ok())
        .map(|record| record.to_vec())
}
