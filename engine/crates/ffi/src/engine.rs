// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::c_void;

use temperline_analysis::stabilisation::FrameCorrection;
use temperline_colour::ColourTable;
use temperline_core::block_on;
use temperline_gpu::{DetailLevel, EngineConfiguration, VideoEngine};
use temperline_metal::MetalBackend;
use temperline_model::{OutputFrame, Plane, Raster, Rational, ScanType, VideoFrame};

use crate::status::{Failure, TL_OK, guard};

pub const TL_SCAN_TOP_FIRST: u32 = 0;
pub const TL_SCAN_BOTTOM_FIRST: u32 = 1;
pub const TL_SCAN_PROGRESSIVE: u32 = 2;
pub const TL_DETAIL_OFF: u32 = 0;
pub const TL_DETAIL_NATURAL: u32 = 1;
pub const TL_DETAIL_CRISP: u32 = 2;
pub const TL_COLOUR_TABLE_CELLS: usize = 35937;

pub struct TlEngine {
    engine: VideoEngine<MetalBackend>,
    frames: Vec<OutputFrame>,
    broken: bool,
}

#[repr(C)]
pub struct TlConfiguration {
    pub source_width: usize,
    pub source_height: usize,
    pub output_width: usize,
    pub output_height: usize,
    pub scan: u32,
    pub detail: u32,
    pub ten_bit: bool,
    pub draft: bool,
    pub remaster: bool,
}

#[repr(C)]
pub struct TlFrameInput {
    pub luma: *const u8,
    pub cb: *const u8,
    pub cr: *const u8,
    pub width: usize,
    pub height: usize,
    pub time_numerator: i64,
    pub time_denominator: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TlTime {
    pub numerator: i64,
    pub denominator: i64,
}

#[repr(C)]
pub struct TlCorrection {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub zoom: f32,
}

pub type TlColourProvider =
    Option<unsafe extern "C" fn(*mut c_void, TlTime, *mut f32, usize) -> bool>;
pub type TlCorrectionProvider =
    Option<unsafe extern "C" fn(*mut c_void, TlTime, *mut TlCorrection) -> bool>;

struct Context {
    pointer: *mut c_void,
    release: Option<unsafe extern "C" fn(*mut c_void)>,
}

// SAFETY: the setters require a context and callbacks that are usable from the engine's thread.
unsafe impl Send for Context {}

impl Context {
    fn pointer(&self) -> *mut c_void {
        self.pointer
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            // SAFETY: the provider owns its context and releases it once.
            unsafe { release(self.pointer) };
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `configuration` must be readable and `out` writable.
pub unsafe extern "C" fn tl_engine_create(
    configuration: *const TlConfiguration,
    out: *mut *mut TlEngine,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a readable configuration or null.
        let wanted = unsafe { configuration.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        if out.is_null() {
            return Err(Failure::invalid_argument());
        }
        let engine = Box::new(TlEngine {
            engine: VideoEngine::new(MetalBackend::new()?, parsed(wanted)?)?,
            frames: Vec::new(),
            broken: false,
        });
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(Box::into_raw(engine)) };
        Ok(TL_OK)
    })
}

fn parsed(wanted: &TlConfiguration) -> Result<EngineConfiguration, Failure> {
    let scan = match wanted.scan {
        TL_SCAN_TOP_FIRST => ScanType::TopFirst,
        TL_SCAN_BOTTOM_FIRST => ScanType::BottomFirst,
        TL_SCAN_PROGRESSIVE => ScanType::Progressive,
        _ => return Err(Failure::invalid_argument()),
    };
    let detail = detail_level(wanted.detail)?;
    Ok(EngineConfiguration {
        source: Raster::new(wanted.source_width, wanted.source_height),
        output: Raster::new(wanted.output_width, wanted.output_height),
        scan,
        ten_bit: wanted.ten_bit,
        detail,
        draft: wanted.draft,
        remaster: wanted.remaster,
    })
}

pub(crate) fn detail_level(code: u32) -> Result<DetailLevel, Failure> {
    match code {
        TL_DETAIL_OFF => Ok(DetailLevel::Off),
        TL_DETAIL_NATURAL => Ok(DetailLevel::Natural),
        TL_DETAIL_CRISP => Ok(DetailLevel::Crisp),
        _ => Err(Failure::invalid_argument()),
    }
}

fn with_engine(
    engine: *mut TlEngine,
    work: impl FnOnce(&mut TlEngine) -> Result<(), Failure>,
) -> i32 {
    guard(|| {
        // SAFETY: callers pass a live engine that no other call is using.
        let engine = unsafe { engine.as_mut() }.ok_or_else(Failure::invalid_argument)?;
        if engine.broken {
            return Err(temperline_gpu::EngineError::RenderFailed.into());
        }
        engine.broken = true;
        let result = work(engine);
        engine.broken = false;
        result.map(|()| TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live; `context` must suit `provider` and `release` until the engine drops it.
pub unsafe extern "C" fn tl_engine_set_colour(
    engine: *mut TlEngine,
    context: *mut c_void,
    provider: TlColourProvider,
    release: Option<unsafe extern "C" fn(*mut c_void)>,
) -> i32 {
    let context = Context {
        pointer: context,
        release,
    };
    with_engine(engine, |engine| {
        let provider = provider.ok_or_else(Failure::invalid_argument)?;
        engine.engine.set_colour(Box::new(move |time| {
            let mut values = vec![[0.0_f32; 3]; TL_COLOUR_TABLE_CELLS];
            // SAFETY: the buffer holds three floats for each of the cells it announces.
            let filled = unsafe {
                provider(
                    context.pointer(),
                    time_of(time),
                    values.as_mut_ptr().cast(),
                    values.len(),
                )
            };
            if filled {
                ColourTable { values }
            } else {
                ColourTable::identity()
            }
        }));
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live; `context` must suit `provider` and `release` until the engine drops it.
pub unsafe extern "C" fn tl_engine_set_stabilisation(
    engine: *mut TlEngine,
    context: *mut c_void,
    provider: TlCorrectionProvider,
    release: Option<unsafe extern "C" fn(*mut c_void)>,
) -> i32 {
    let context = Context {
        pointer: context,
        release,
    };
    with_engine(engine, |engine| {
        let provider = provider.ok_or_else(Failure::invalid_argument)?;
        engine.engine.set_stabilisation(Box::new(move |time| {
            let mut found = TlCorrection {
                x: 0.0,
                y: 0.0,
                angle: 0.0,
                zoom: 1.0,
            };
            // SAFETY: `found` is writable for the duration of the call.
            let applies = unsafe { provider(context.pointer(), time_of(time), &mut found) };
            applies.then_some(FrameCorrection {
                x: found.x,
                y: found.y,
                angle: found.angle,
                zoom: found.zoom,
            })
        }));
        Ok(())
    })
}

pub(crate) fn time_of(time: Rational) -> TlTime {
    TlTime {
        numerator: time.numerator(),
        denominator: time.denominator(),
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live.
pub unsafe extern "C" fn tl_engine_set_noise(engine: *mut TlEngine, level: f32) -> i32 {
    with_engine(engine, |engine| {
        engine.engine.set_noise(level);
        Ok(())
    })
}

unsafe fn copied_frame(input: *const TlFrameInput) -> Result<VideoFrame, Failure> {
    // SAFETY: the caller passes a readable input or null.
    let input = unsafe { input.as_ref() }.ok_or_else(Failure::invalid_argument)?;
    let plane = |samples: *const u8, width: usize, height: usize| {
        let length = width
            .checked_mul(height)
            .filter(|&length| length <= 8192 * 8192);
        match length {
            Some(length) if !samples.is_null() => Ok(Plane {
                width,
                height,
                // SAFETY: the caller's plane holds `width * height` bytes.
                samples: unsafe { std::slice::from_raw_parts(samples, length) }.to_vec(),
            }),
            _ => Err(Failure::invalid_argument()),
        }
    };
    Ok(VideoFrame {
        luma: plane(input.luma, input.width, input.height)?,
        cb: plane(input.cb, input.width / 2, input.height / 2)?,
        cr: plane(input.cr, input.width / 2, input.height / 2)?,
        presentation_time: Rational::new(input.time_numerator, input.time_denominator),
        top_field_first: true,
        repeat_first_field: false,
        is_progressive: false,
        is_damaged: false,
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live and `input` readable with planes of the announced size.
pub unsafe extern "C" fn tl_engine_process(
    engine: *mut TlEngine,
    input: *const TlFrameInput,
    frame_period: TlTime,
    has_limit: bool,
    limit: TlTime,
) -> i32 {
    with_engine(engine, |engine| {
        // SAFETY: forwarded from this function's contract.
        let frame = unsafe { copied_frame(input) }?;
        let period = Rational::new(frame_period.numerator, frame_period.denominator);
        let limit = has_limit.then(|| Rational::new(limit.numerator, limit.denominator));
        engine.frames = block_on(engine.engine.process(&frame, period, limit))?;
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live.
pub unsafe extern "C" fn tl_engine_finish(
    engine: *mut TlEngine,
    has_limit: bool,
    limit: TlTime,
) -> i32 {
    with_engine(engine, |engine| {
        let limit = has_limit.then(|| Rational::new(limit.numerator, limit.denominator));
        engine.frames = block_on(engine.engine.finish(limit))?;
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live.
pub unsafe extern "C" fn tl_engine_reset(engine: *mut TlEngine) -> i32 {
    with_engine(engine, |engine| {
        engine.frames.clear();
        engine.engine.reset();
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live and `input` readable with planes of the announced size.
pub unsafe extern "C" fn tl_engine_render_original(
    engine: *mut TlEngine,
    input: *const TlFrameInput,
) -> i32 {
    with_engine(engine, |engine| {
        // SAFETY: forwarded from this function's contract.
        let frame = unsafe { copied_frame(input) }?;
        engine.frames = vec![block_on(engine.engine.render_original(&frame))?];
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live.
pub unsafe extern "C" fn tl_engine_render_last_again(engine: *mut TlEngine) -> i32 {
    with_engine(engine, |engine| {
        engine.frames = block_on(engine.engine.render_last_again())?
            .into_iter()
            .collect();
        Ok(())
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be null or live.
pub unsafe extern "C" fn tl_engine_frame_count(engine: *const TlEngine) -> usize {
    let mut count = 0;
    guard(|| {
        // SAFETY: the caller passes a live engine or null.
        count = unsafe { engine.as_ref() }.map_or(0, |engine| engine.frames.len());
        Ok(TL_OK)
    });
    count
}

pub(crate) unsafe fn copy_planes(
    frame: &OutputFrame,
    time: *mut TlTime,
    [(luma, luma_stride), (chroma, chroma_stride)]: [(*mut u8, usize); 2],
) -> Result<(), Failure> {
    let row = frame.size.width * if frame.ten_bit { 2 } else { 1 };
    let planes = [
        (&frame.luma, luma, luma_stride, frame.size.height),
        (&frame.chroma, chroma, chroma_stride, frame.size.height / 2),
    ];
    for (source, target, stride, rows) in planes {
        if time.is_null() || target.is_null() || stride < row || source.len() != row * rows {
            return Err(Failure::invalid_argument());
        }
        for (index, line) in source.chunks_exact(row).enumerate() {
            // SAFETY: `index < rows` and the caller's plane holds `rows` rows of `stride` bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(line.as_ptr(), target.add(index * stride), row);
            }
        }
    }
    // SAFETY: `time` was checked above and the caller promises it is writable.
    unsafe { time.write(time_of(frame.time)) };
    Ok(())
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be live, `time` writable, and each plane writable for `stride * rows` bytes.
pub unsafe extern "C" fn tl_engine_copy_frame(
    engine: *const TlEngine,
    index: usize,
    time: *mut TlTime,
    luma: *mut u8,
    luma_stride: usize,
    chroma: *mut u8,
    chroma_stride: usize,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live engine or null.
        let engine = unsafe { engine.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let frame = engine
            .frames
            .get(index)
            .ok_or_else(Failure::invalid_argument)?;
        let planes = [(luma, luma_stride), (chroma, chroma_stride)];
        // SAFETY: forwarded from this function's contract.
        unsafe { copy_planes(frame, time, planes) }?;
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `engine` must be null or come from `tl_engine_create` and not be used again.
pub unsafe extern "C" fn tl_engine_destroy(engine: *mut TlEngine) {
    guard(|| {
        if !engine.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(engine) });
        }
        Ok(TL_OK)
    });
}
