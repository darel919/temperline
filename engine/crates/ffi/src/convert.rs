// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::{CStr, OsStr, c_char, c_void};
use std::fs::{File, OpenOptions};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::path::PathBuf;

use temperline_core::{
    ClipSettings, Control, Conversion, ConversionResult, OutputSettings, Progress, Recording,
    block_on, convert,
};
use temperline_encode::VideoToolboxEncoder;
use temperline_metal::MetalBackend;
use temperline_model::{ByteSource, VideoCodec};
use temperline_mp4::Sink;

use crate::analysis::TlAnalysis;
use crate::control::{TlControl, control_or_new};
use crate::engine::{TlTime, time_of};
use crate::recording::TlRecording;
use crate::settings::{
    TL_CODEC_H264, TL_CODEC_HEVC, TlClipSettings, TlOutputSettings, clip_settings, output_settings,
};
use crate::status::{Failure, TL_OK, guard};

#[repr(C)]
pub struct TlConversionRequest {
    pub clip: TlClipSettings,
    pub output: TlOutputSettings,
    pub path: *const c_char,
    pub recorded_at_unix_seconds: i64,
    pub sample_seconds: u32,
    pub has_recorded_at: bool,
    pub has_sample_seconds: bool,
}

#[repr(C)]
pub struct TlProgress {
    pub frames_done: u64,
    pub frames_total: u64,
    pub luma: *const u8,
    pub luma_length: usize,
    pub chroma: *const u8,
    pub chroma_length: usize,
    pub width: usize,
    pub height: usize,
    pub time: TlTime,
    pub ten_bit: bool,
}

#[repr(C)]
pub struct TlConversionResult {
    pub frames: u64,
    pub expected_frames: u64,
    pub duration: TlTime,
    pub codec: u32,
    pub audio_channels: u16,
    pub ten_bit: bool,
    pub hardware: bool,
    pub repaired_damage: bool,
}

pub type TlProgressCallback = Option<unsafe extern "C" fn(*mut c_void, *const TlProgress)>;

struct OutputFile(File);

impl Sink for OutputFile {
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> std::io::Result<()> {
        self.0.write_all_at(bytes, offset)
    }
}

impl ByteSource for OutputFile {
    fn len(&self) -> u64 {
        self.0.metadata().map_or(0, |metadata| metadata.len())
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        self.0.read_at(buffer, offset).unwrap_or(0)
    }
}

struct Unfinished(Option<PathBuf>);

impl Unfinished {
    fn create(path: PathBuf) -> Result<(Self, OutputFile), Failure> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| Failure::writing(&error))?;
        Ok((Self(Some(path)), OutputFile(file)))
    }

    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn matching(recording: &Recording, analysis: &TlAnalysis) -> Result<(), Failure> {
    let (found, analysed) = (recording.info(), &analysis.0.info);
    if (found.raster, found.frame_rate) == (analysed.raster, analysed.frame_rate) {
        Ok(())
    } else {
        Err(Failure::invalid_argument())
    }
}

struct Job<'a> {
    analysis: &'a TlAnalysis,
    path: PathBuf,
    clip: ClipSettings,
    output: OutputSettings,
    recorded_at_unix_seconds: Option<i64>,
    sample_seconds: Option<u32>,
}

impl<'a> Job<'a> {
    unsafe fn parse(
        analysis: &'a TlAnalysis,
        request: &TlConversionRequest,
    ) -> Result<Self, Failure> {
        if request.path.is_null() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: the caller passes a terminated path.
        let path = unsafe { CStr::from_ptr(request.path) };
        Ok(Self {
            analysis,
            path: PathBuf::from(OsStr::from_bytes(path.to_bytes())),
            clip: clip_settings(&request.clip)?,
            output: output_settings(&request.output)?,
            recorded_at_unix_seconds: request
                .has_recorded_at
                .then_some(request.recorded_at_unix_seconds),
            sample_seconds: request.has_sample_seconds.then_some(request.sample_seconds),
        })
    }

    fn write(
        &self,
        recording: &Recording,
        control: &Control,
        report: impl FnMut(Progress<'_>),
    ) -> Result<(ConversionResult, Unfinished), Failure> {
        matching(recording, self.analysis)?;
        let backend = MetalBackend::new()?;
        let (unfinished, sink) = Unfinished::create(self.path.clone())?;
        let conversion = Conversion {
            recording,
            analysis: &self.analysis.0,
            clip: &self.clip,
            output: self.output,
            recorded_at_unix_seconds: self.recorded_at_unix_seconds,
            sample_seconds: self.sample_seconds,
        };
        let encoder = VideoToolboxEncoder::new();
        let (result, sink) =
            block_on(convert(conversion, backend, encoder, sink, control, report))?;
        sink.0
            .sync_all()
            .map_err(|error| Failure::writing(&error))?;
        Ok((result, unfinished))
    }
}

fn shown(found: Progress<'_>) -> TlProgress {
    let frame = found.frame;
    TlProgress {
        frames_done: found.frames_done,
        frames_total: found.frames_total,
        luma: frame.luma.as_ptr(),
        luma_length: frame.luma.len(),
        chroma: frame.chroma.as_ptr(),
        chroma_length: frame.chroma.len(),
        width: frame.size.width,
        height: frame.size.height,
        time: time_of(frame.time),
        ten_bit: frame.ten_bit,
    }
}

fn summary(result: &ConversionResult) -> TlConversionResult {
    TlConversionResult {
        frames: result.frames,
        expected_frames: result.expected_frames,
        duration: time_of(result.duration),
        codec: match result.encoder.codec {
            VideoCodec::Hevc => TL_CODEC_HEVC,
            VideoCodec::H264 => TL_CODEC_H264,
        },
        audio_channels: result.audio_channels.unwrap_or(0),
        ten_bit: result.encoder.ten_bit,
        hardware: result.encoder.hardware,
        repaired_damage: result.repaired_damage,
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `recording` and `analysis` must be live, `request` readable with a C string path, `control` null
/// or live, `out` writable, and `context` must suit `progress`, which is called on this thread.
pub unsafe extern "C" fn tl_convert(
    recording: *const TlRecording,
    analysis: *const TlAnalysis,
    request: *const TlConversionRequest,
    control: *const TlControl,
    context: *mut c_void,
    progress: TlProgressCallback,
    out: *mut TlConversionResult,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes live handles and a readable request, or null.
        let (recording, analysis, request) =
            unsafe { (recording.as_ref(), analysis.as_ref(), request.as_ref()) };
        let (Some(recording), Some(analysis), Some(request)) = (recording, analysis, request)
        else {
            return Err(Failure::invalid_argument());
        };
        if out.is_null() {
            return Err(Failure::invalid_argument());
        }
        // SAFETY: forwarded from this function's contract.
        let (job, control) = unsafe { (Job::parse(analysis, request)?, control_or_new(control)) };
        let report = |found: Progress<'_>| {
            if let Some(progress) = progress {
                // SAFETY: the planes are borrowed until the callback returns.
                unsafe { progress(context, &shown(found)) };
            }
        };
        let mut pending = None;
        let result = recording.run(|recording| {
            let (result, unfinished) = job.write(recording, &control, report)?;
            pending = Some(unfinished);
            Ok(result)
        })?;
        if let Some(unfinished) = pending {
            unfinished.keep();
        }
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(summary(&result)) };
        Ok(TL_OK)
    })
}
