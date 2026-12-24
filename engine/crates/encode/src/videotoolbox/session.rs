// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::Arc;

use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_media::{
    CMTime, kCMFormatDescriptionColorPrimaries_EBU_3213,
    kCMFormatDescriptionColorPrimaries_SMPTE_C, kCMFormatDescriptionTransferFunction_ITU_R_709_2,
    kCMFormatDescriptionYCbCrMatrix_ITU_R_601_4, kCMTimeInvalid, kCMVideoCodecType_H264,
    kCMVideoCodecType_HEVC,
};
use objc2_core_video::{
    kCVPixelBufferHeightKey, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey,
};
use objc2_video_toolbox::{
    VTCompressionSession, VTSessionCopyProperty, VTSessionSetProperty,
    kVTCompressionPropertyKey_ColorPrimaries, kVTCompressionPropertyKey_ExpectedFrameRate,
    kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration,
    kVTCompressionPropertyKey_PrioritizeEncodingSpeedOverQuality,
    kVTCompressionPropertyKey_ProfileLevel, kVTCompressionPropertyKey_Quality,
    kVTCompressionPropertyKey_RealTime, kVTCompressionPropertyKey_TransferFunction,
    kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder,
    kVTCompressionPropertyKey_YCbCrMatrix, kVTProfileLevel_H264_High_AutoLevel,
    kVTProfileLevel_HEVC_Main_AutoLevel, kVTProfileLevel_HEVC_Main10_AutoLevel,
    kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder,
};
use temperline_model::{
    EncodeConfig, EncodeError, EncodedSample, OutputFrame, Rational, VideoCodec,
};

use super::output::{Shared, receive};
use super::pixels::{self, Layout};
use super::{check, failure};

const MAX_PENDING_FRAMES: usize = 16;
const KEYFRAME_SECONDS: f64 = 0.5;

pub(super) struct Session {
    raw: CFRetained<VTCompressionSession>,
    shared: Arc<Shared>,
    layout: Layout,
    duration: CMTime,
    submitted: VecDeque<CMTime>,
}

impl Session {
    pub(super) fn new(config: &EncodeConfig) -> Result<Self, EncodeError> {
        let layout = Layout::new(config)?;
        let duration = frame_duration(config.frame_rate)?;
        let shared = Arc::new(Shared::default());
        let raw = create(config, layout, &shared)?;
        let session = Self {
            raw,
            shared,
            layout,
            duration,
            submitted: VecDeque::new(),
        };
        session.apply(config)?;
        Ok(session)
    }

    fn apply(&self, config: &EncodeConfig) -> Result<(), EncodeError> {
        let quality = CFNumber::new_f64(f64::from(config.quality));
        let interval = CFNumber::new_f64(KEYFRAME_SECONDS);
        let rate = CFNumber::new_f64(config.frame_rate.seconds());
        // SAFETY: these are immutable CFString constants exported by VideoToolbox and CoreMedia.
        unsafe {
            let profile = match (config.codec, config.ten_bit) {
                (VideoCodec::Hevc, true) => kVTProfileLevel_HEVC_Main10_AutoLevel,
                (VideoCodec::Hevc, false) => kVTProfileLevel_HEVC_Main_AutoLevel,
                (VideoCodec::H264, _) => kVTProfileLevel_H264_High_AutoLevel,
            };
            let primaries = if config.pal {
                kCMFormatDescriptionColorPrimaries_EBU_3213
            } else {
                kCMFormatDescriptionColorPrimaries_SMPTE_C
            };
            self.set(kVTCompressionPropertyKey_ProfileLevel, profile)?;
            self.set(kVTCompressionPropertyKey_Quality, &quality)?;
            self.set(
                kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration,
                &interval,
            )?;
            self.set(kVTCompressionPropertyKey_ExpectedFrameRate, &rate)?;
            self.set(kVTCompressionPropertyKey_RealTime, CFBoolean::new(false))?;
            self.set(
                kVTCompressionPropertyKey_PrioritizeEncodingSpeedOverQuality,
                CFBoolean::new(true),
            )?;
            self.set(kVTCompressionPropertyKey_ColorPrimaries, primaries)?;
            self.set(
                kVTCompressionPropertyKey_TransferFunction,
                kCMFormatDescriptionTransferFunction_ITU_R_709_2,
            )?;
            self.set(
                kVTCompressionPropertyKey_YCbCrMatrix,
                kCMFormatDescriptionYCbCrMatrix_ITU_R_601_4,
            )?;
        }
        // SAFETY: the session is valid and fully configured.
        check(unsafe { self.raw.prepare_to_encode_frames() }, "prepare")
    }

    fn set(&self, key: &CFString, value: &CFType) -> Result<(), EncodeError> {
        // SAFETY: the session is valid and every caller passes the value type the key documents.
        let status = unsafe { VTSessionSetProperty(&self.raw, key, Some(value)) };
        check(status, &format!("setting {key}"))
    }

    pub(super) fn uses_hardware(&self) -> Result<bool, EncodeError> {
        let mut value: *const CFBoolean = ptr::null();
        // SAFETY: the property is a CFBoolean and the out pointer receives one owned reference.
        let status = unsafe {
            VTSessionCopyProperty(
                &self.raw,
                kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder,
                None,
                (&raw mut value).cast::<c_void>(),
            )
        };
        check(status, "reading hardware use")?;
        // SAFETY: a non-null result of a copy call is owned by the caller.
        let value =
            NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) });
        Ok(value.is_some_and(|value| value.as_bool()))
    }

    pub(super) fn submit(&mut self, frame: &OutputFrame) -> Result<(), EncodeError> {
        self.apply_back_pressure()?;
        let time = media_time(frame.time)?;
        let buffer = pixels::fill(&self.raw, self.layout, frame)?;
        self.shared.began();
        // SAFETY: the buffer matches the session's format and is not touched after this call.
        let status = unsafe {
            self.raw.encode_frame(
                &buffer,
                time,
                self.duration,
                None,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status != 0 {
            self.shared.abandoned();
        }
        check(status, "encoding")?;
        self.submitted.push_back(time);
        if self.submitted.len() > MAX_PENDING_FRAMES {
            self.submitted.pop_front();
        }
        Ok(())
    }

    fn apply_back_pressure(&self) -> Result<(), EncodeError> {
        if self.shared.pending() < MAX_PENDING_FRAMES {
            return Ok(());
        }
        match self.submitted.get(self.submitted.len() / 2) {
            Some(&time) => self.complete_until(time),
            None => Ok(()),
        }
    }

    pub(super) fn complete(&self) -> Result<(), EncodeError> {
        // SAFETY: kCMTimeInvalid is an immutable constant meaning "complete every frame".
        self.complete_until(unsafe { kCMTimeInvalid })
    }

    fn complete_until(&self, time: CMTime) -> Result<(), EncodeError> {
        // SAFETY: the session is valid; the call blocks until the callbacks have run.
        check(
            unsafe { self.raw.complete_frames(time) },
            "completing frames",
        )
    }

    pub(super) fn drain(&self) -> Result<Vec<EncodedSample>, EncodeError> {
        self.shared.drain()
    }

    pub(super) fn codec_configuration(&self) -> Option<Vec<u8>> {
        self.shared.configuration()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.complete();
        // SAFETY: invalidation stops all callbacks before `shared` is released.
        unsafe { self.raw.invalidate() };
    }
}

fn create(
    config: &EncodeConfig,
    layout: Layout,
    shared: &Arc<Shared>,
) -> Result<CFRetained<VTCompressionSession>, EncodeError> {
    let codec = match config.codec {
        VideoCodec::Hevc => kCMVideoCodecType_HEVC,
        VideoCodec::H264 => kCMVideoCodecType_H264,
    };
    let format = CFNumber::new_i32(layout.pixel_format() as i32);
    let width = CFNumber::new_i32(layout.width);
    let height = CFNumber::new_i32(layout.height);
    let surface = CFDictionary::<CFString, CFType>::from_slices(&[], &[]);
    // SAFETY: these are immutable CFString constants exported by CoreVideo and VideoToolbox.
    let (attributes, specification) = unsafe {
        (
            CFDictionary::<CFString, CFType>::from_slices(
                &[
                    kCVPixelBufferPixelFormatTypeKey,
                    kCVPixelBufferWidthKey,
                    kCVPixelBufferHeightKey,
                    kCVPixelBufferIOSurfacePropertiesKey,
                ],
                &[&format, &width, &height, surface.as_ref()],
            ),
            CFDictionary::<CFString, CFType>::from_slices(
                &[kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder],
                &[CFBoolean::new(true)],
            ),
        )
    };
    let mut raw: *mut VTCompressionSession = ptr::null_mut();
    // SAFETY: the dictionaries hold CF types, and the callback context outlives the session
    // because `Session` invalidates it before dropping `shared`.
    let status = unsafe {
        VTCompressionSession::create(
            None,
            layout.width,
            layout.height,
            codec,
            Some(specification.as_opaque()),
            Some(attributes.as_opaque()),
            None,
            Some(receive),
            Arc::as_ptr(shared).cast_mut().cast::<c_void>(),
            NonNull::from(&mut raw),
        )
    };
    check(status, "creating the compression session")?;
    let raw = NonNull::new(raw).ok_or_else(|| failure("no compression session"))?;
    // SAFETY: a successful create returns one owned reference.
    Ok(unsafe { CFRetained::from_raw(raw) })
}

pub(super) fn media_time(time: Rational) -> Result<CMTime, EncodeError> {
    let timescale = i32::try_from(time.denominator())
        .map_err(|_| failure("time denominator does not fit a media timescale"))?;
    // SAFETY: CMTimeMake accepts any value with a positive timescale.
    Ok(unsafe { CMTime::new(time.numerator(), timescale) })
}

fn frame_duration(rate: Rational) -> Result<CMTime, EncodeError> {
    if rate <= Rational::ZERO {
        return Err(failure("frame rate must be positive"));
    }
    media_time(Rational::new(rate.denominator(), rate.numerator()))
}
