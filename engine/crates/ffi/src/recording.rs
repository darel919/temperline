// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::{Arc, Mutex, PoisonError};

use temperline_core::Recording;
use temperline_model::{AudioCodec, ByteSource, ClipInfo, DisplayShape, ScanSource, ScanType};
use temperline_mp4::probe;

use crate::engine::{
    TL_SCAN_BOTTOM_FIRST, TL_SCAN_PROGRESSIVE, TL_SCAN_TOP_FIRST, TlTime, time_of,
};
use crate::source::{Source, TlSource, adopt};
use crate::status::{Failure, TL_OK, TL_READ_FAILED, guard};

pub const TL_SHAPE_FOUR_BY_THREE: u32 = 1;
pub const TL_SHAPE_SIXTEEN_BY_NINE: u32 = 2;
pub const TL_SCAN_SOURCE_STREAM: u32 = 0;
pub const TL_SCAN_SOURCE_CONTENT: u32 = 1;
pub const TL_SCAN_SOURCE_USER: u32 = 2;
pub const TL_AUDIO_NONE: u32 = 0;
pub const TL_AUDIO_AC3: u32 = 1;
pub const TL_AUDIO_MPEG_LAYER2: u32 = 2;
pub const TL_AUDIO_LPCM: u32 = 3;
pub const TL_MAXIMUM_PARTS: usize = 4096;

#[repr(C)]
pub struct TlClipInfo {
    pub width: usize,
    pub height: usize,
    pub frame_rate: TlTime,
    pub duration: TlTime,
    pub shape: u32,
    pub scan: u32,
    pub scan_source: u32,
    pub audio_codec: u32,
    pub audio_sample_rate: u32,
    pub audio_channels: u16,
    pub audio_bits_per_sample: u16,
    pub uses_repeat_first_field: bool,
}

pub(crate) fn described(info: &ClipInfo) -> TlClipInfo {
    TlClipInfo {
        width: info.raster.width,
        height: info.raster.height,
        frame_rate: time_of(info.frame_rate),
        duration: time_of(info.duration),
        shape: match info.shape {
            DisplayShape::FourByThree => TL_SHAPE_FOUR_BY_THREE,
            DisplayShape::SixteenByNine => TL_SHAPE_SIXTEEN_BY_NINE,
        },
        scan: match info.scan {
            ScanType::TopFirst => TL_SCAN_TOP_FIRST,
            ScanType::BottomFirst => TL_SCAN_BOTTOM_FIRST,
            ScanType::Progressive => TL_SCAN_PROGRESSIVE,
        },
        scan_source: match info.scan_source {
            ScanSource::Stream => TL_SCAN_SOURCE_STREAM,
            ScanSource::Content => TL_SCAN_SOURCE_CONTENT,
            ScanSource::User => TL_SCAN_SOURCE_USER,
        },
        audio_codec: info.audio.map_or(TL_AUDIO_NONE, |audio| match audio.codec {
            AudioCodec::Ac3 => TL_AUDIO_AC3,
            AudioCodec::MpegLayer2 => TL_AUDIO_MPEG_LAYER2,
            AudioCodec::Lpcm => TL_AUDIO_LPCM,
        }),
        audio_sample_rate: info.audio.map_or(0, |audio| audio.sample_rate),
        audio_channels: info.audio.map_or(0, |audio| audio.channels),
        audio_bits_per_sample: info.audio.map_or(0, |audio| audio.bits_per_sample),
        uses_repeat_first_field: info.uses_repeat_first_field,
    }
}

pub(crate) struct Health {
    sources: Vec<Source>,
    failed: Mutex<Option<String>>,
}

impl Health {
    pub(crate) fn check(&self) -> Result<(), Failure> {
        let mut failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        for source in &self.sources {
            let found = source.take_failure();
            if failed.is_none() {
                *failed = found;
            }
        }
        match failed.as_ref() {
            Some(message) => Err(Failure::new(TL_READ_FAILED, message.clone())),
            None => Ok(()),
        }
    }

    pub(crate) fn after<T, E: Into<Failure>>(&self, result: Result<T, E>) -> Result<T, Failure> {
        self.check()?;
        result.map_err(Into::into)
    }
}

pub struct TlRecording {
    recording: Recording,
    health: Arc<Health>,
}

impl TlRecording {
    pub(crate) fn run<T>(
        &self,
        work: impl FnOnce(&Recording) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        self.health.check()?;
        let result = work(&self.recording);
        self.health.after(result)
    }

    pub(crate) fn share(&self) -> Result<(Recording, Arc<Health>), Failure> {
        self.health.check()?;
        Ok((self.recording.clone(), self.health.clone()))
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `source` must be readable and `out` writable. Ownership of the source's context passes to this
/// call, which releases it even when it fails.
pub unsafe extern "C" fn tl_probe(source: *const TlSource, out: *mut TlClipInfo) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a readable source or null.
        let source = unsafe { source.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let adopted = adopt(*source);
        if source.read.is_none() || out.is_null() {
            return Err(Failure::invalid_argument());
        }
        let health = Health {
            sources: vec![adopted.clone()],
            failed: Mutex::new(None),
        };
        let info = health.after(probe(adopted))?;
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(described(&info)) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `sources` must hold `count` entries and `out` must be writable. Ownership of every context
/// passes to this call, which releases it when the recording closes or the call fails.
pub unsafe extern "C" fn tl_recording_open(
    sources: *const TlSource,
    count: usize,
    out: *mut *mut TlRecording,
) -> i32 {
    guard(|| {
        if sources.is_null() || count == 0 || count > TL_MAXIMUM_PARTS {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: the caller's array holds `count` sources.
        let sources = unsafe { std::slice::from_raw_parts(sources, count) };
        let readable = sources.iter().all(|source| source.read.is_some());
        let sources: Vec<Source> = sources.iter().map(|&source| adopt(source)).collect();
        if !readable || out.is_null() {
            return Err(Failure::invalid_argument());
        }
        let shared = sources
            .iter()
            .map(|source| source.clone() as Arc<dyn ByteSource>)
            .collect();
        let health = Health {
            sources,
            failed: Mutex::new(None),
        };
        let recording = health.after(Recording::open(shared))?;
        let health = Arc::new(health);
        let handle = Box::new(TlRecording { recording, health });
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(Box::into_raw(handle)) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `recording` must be live and `out` writable.
pub unsafe extern "C" fn tl_recording_info(
    recording: *const TlRecording,
    out: *mut TlClipInfo,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live recording or null.
        let handle = unsafe { recording.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        if out.is_null() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(described(handle.recording.info())) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `recording` must be null or come from `tl_recording_open` and not be used again.
pub unsafe extern "C" fn tl_recording_close(recording: *mut TlRecording) {
    guard(|| {
        if !recording.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(recording) });
        }
        Ok(TL_OK)
    });
}
