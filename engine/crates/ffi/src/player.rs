// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_core::{Player, PlayerSettings, Still, block_on};
use temperline_gpu::EngineError;
use temperline_metal::MetalBackend;
use temperline_model::{AudioCodec, AudioPacket, OutputFrame, Rational};

use crate::analysis::TlAnalysis;
use crate::engine::{TlTime, copy_planes, time_of};
use crate::motion::TlMotion;
use crate::recording::{Health, TL_AUDIO_AC3, TL_AUDIO_LPCM, TL_AUDIO_MPEG_LAYER2, TlRecording};
use crate::settings::{TlClipSettings, TlOutputSettings, clip_settings, output_settings};
use crate::status::{Failure, TL_END, TL_OK, guard};

pub const TL_SIDE_BEFORE: u32 = 0;
pub const TL_SIDE_AFTER: u32 = 1;

type Backends = fn() -> Result<MetalBackend, EngineError>;

pub struct TlPlayer {
    player: Player<MetalBackend, Backends>,
    health: Arc<Health>,
    before: Vec<OutputFrame>,
    after: Vec<OutputFrame>,
    audio: Option<AudioPacket>,
    broken: bool,
}

impl TlPlayer {
    fn show(&mut self, still: Still) {
        self.before = still.before.into_iter().collect();
        self.after = still.after.into_iter().collect();
    }

    fn frames(&self, side: u32) -> Result<&[OutputFrame], Failure> {
        match side {
            TL_SIDE_BEFORE => Ok(&self.before),
            TL_SIDE_AFTER => Ok(&self.after),
            _ => Err(Failure::invalid_argument()),
        }
    }
}

#[repr(C)]
pub struct TlPlayerChange {
    pub rebuilt: bool,
    pub needs_motion: bool,
}

#[repr(C)]
pub struct TlPlayerFrame {
    pub width: usize,
    pub height: usize,
    pub time: TlTime,
}

#[repr(C)]
pub struct TlAudioPacket {
    pub data: *const u8,
    pub length: usize,
    pub time: TlTime,
    pub duration: TlTime,
    pub samples: usize,
    pub codec: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
}

fn with_player(
    player: *mut TlPlayer,
    work: impl FnOnce(&mut TlPlayer) -> Result<i32, Failure>,
) -> i32 {
    guard(|| {
        // SAFETY: callers pass a live player that no other call is using.
        let player = unsafe { player.as_mut() }.ok_or_else(Failure::invalid_argument)?;
        if player.broken {
            return Err(EngineError::RenderFailed.into());
        }
        player.health.check()?;
        player.broken = true;
        let result = work(player);
        player.broken = false;
        player.health.check()?;
        result
    })
}

fn time(value: TlTime) -> Rational {
    Rational::new(value.numerator, value.denominator)
}

#[unsafe(no_mangle)]
/// # Safety
/// `recording` must be live and `out` writable. The player keeps the recording's sources alive.
pub unsafe extern "C" fn tl_player_create(
    recording: *const TlRecording,
    out: *mut *mut TlPlayer,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live recording or null.
        let recording = unsafe { recording.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        if out.is_null() {
            return Err(Failure::invalid_argument());
        }
        let (recording, health) = recording.share()?;
        let player = Box::new(TlPlayer {
            player: Player::new(recording, MetalBackend::new as Backends),
            health,
            before: Vec::new(),
            after: Vec::new(),
            audio: None,
            broken: false,
        });
        // SAFETY: `out` was checked and the caller promises it is writable.
        unsafe { out.write(Box::into_raw(player)) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` and `analysis` must be live, `clip` and `output` readable and `change` writable.
pub unsafe extern "C" fn tl_player_configure(
    player: *mut TlPlayer,
    analysis: *const TlAnalysis,
    clip: *const TlClipSettings,
    output: *const TlOutputSettings,
    full_quality: bool,
    change: *mut TlPlayerChange,
) -> i32 {
    with_player(player, |player| {
        // SAFETY: the caller passes a live analysis and readable settings, or null.
        let (analysis, clip, output) =
            unsafe { (analysis.as_ref(), clip.as_ref(), output.as_ref()) };
        let (Some(analysis), Some(clip), Some(output)) = (analysis, clip, output) else {
            return Err(Failure::invalid_argument());
        };
        if change.is_null() {
            return Err(Failure::invalid_argument());
        }
        let clip = clip_settings(clip)?;
        let configured = player.player.configure(PlayerSettings {
            analysis: &analysis.0,
            clip: &clip,
            output: output_settings(output)?,
            full_quality,
        })?;
        let found = TlPlayerChange {
            rebuilt: configured.rebuilt,
            needs_motion: configured.needs_motion,
        };
        // SAFETY: `change` was checked and the caller promises it is writable.
        unsafe { change.write(found) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` and `motion` must be live.
pub unsafe extern "C" fn tl_player_set_motion(
    player: *mut TlPlayer,
    motion: *const TlMotion,
) -> i32 {
    with_player(player, |player| {
        // SAFETY: the caller passes a live analysis or null.
        let motion = unsafe { motion.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        player.player.set_motion(motion.0.clone());
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live.
pub unsafe extern "C" fn tl_player_still(player: *mut TlPlayer, at: TlTime) -> i32 {
    with_player(player, |player| {
        let still = block_on(player.player.still(time(at)))?;
        player.show(still);
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live.
pub unsafe extern "C" fn tl_player_refresh(player: *mut TlPlayer, at: TlTime) -> i32 {
    with_player(player, |player| {
        let still = block_on(player.player.refresh(time(at)))?;
        player.show(still);
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live.
pub unsafe extern "C" fn tl_player_start(player: *mut TlPlayer, at: TlTime) -> i32 {
    with_player(player, |player| {
        player.show(Still::default());
        player.player.start(time(at))?;
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live. Returns `TL_END` once the last frames have been handed out with it.
pub unsafe extern "C" fn tl_player_step(player: *mut TlPlayer) -> i32 {
    with_player(player, |player| {
        let step = block_on(player.player.step())?;
        player.before = step.before.into_iter().collect();
        player.after = step.after;
        Ok(if step.ended { TL_END } else { TL_OK })
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live.
pub unsafe extern "C" fn tl_player_stop(player: *mut TlPlayer) -> i32 {
    guard(|| {
        // SAFETY: callers pass a live player that no other call is using.
        let player = unsafe { player.as_mut() }.ok_or_else(Failure::invalid_argument)?;
        player.player.stop();
        player.audio = None;
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live and `packet` writable. The data lasts until the next call on `player`.
pub unsafe extern "C" fn tl_player_next_audio(
    player: *mut TlPlayer,
    until: TlTime,
    packet: *mut TlAudioPacket,
) -> i32 {
    with_player(player, |player| {
        if packet.is_null() {
            return Err(Failure::invalid_argument());
        }
        player.audio = player.player.next_audio(time(until))?;
        let Some(found) = &player.audio else {
            return Ok(TL_END);
        };
        let samples = found.duration * Rational::integer(i64::from(found.info.sample_rate));
        let described = TlAudioPacket {
            data: found.data.as_ptr(),
            length: found.data.len(),
            time: time_of(found.time),
            duration: time_of(found.duration),
            samples: usize::try_from(samples.floor()).unwrap_or(0),
            codec: match found.info.codec {
                AudioCodec::Ac3 => TL_AUDIO_AC3,
                AudioCodec::MpegLayer2 => TL_AUDIO_MPEG_LAYER2,
                AudioCodec::Lpcm => TL_AUDIO_LPCM,
            },
            sample_rate: found.info.sample_rate,
            channels: found.info.channels,
            bits_per_sample: found.info.bits_per_sample,
        };
        // SAFETY: `packet` was checked and the caller promises it is writable.
        unsafe { packet.write(described) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be null or live.
pub unsafe extern "C" fn tl_player_frame_count(player: *const TlPlayer, side: u32) -> usize {
    let mut count = 0;
    guard(|| {
        // SAFETY: the caller passes a live player or null.
        let player = unsafe { player.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        count = player.frames(side)?.len();
        Ok(TL_OK)
    });
    count
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live and `frame` writable.
pub unsafe extern "C" fn tl_player_frame(
    player: *const TlPlayer,
    side: u32,
    index: usize,
    frame: *mut TlPlayerFrame,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live player or null.
        let player = unsafe { player.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let found = player.frames(side)?.get(index);
        let (Some(found), false) = (found, frame.is_null()) else {
            return Err(Failure::invalid_argument());
        };
        let described = TlPlayerFrame {
            width: found.size.width,
            height: found.size.height,
            time: time_of(found.time),
        };
        // SAFETY: `frame` was checked and the caller promises it is writable.
        unsafe { frame.write(described) };
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `player` must be live, `time` writable, and each 8-bit plane writable for `stride * rows` bytes.
pub unsafe extern "C" fn tl_player_copy_frame(
    player: *const TlPlayer,
    side: u32,
    index: usize,
    time: *mut TlTime,
    luma: *mut u8,
    luma_stride: usize,
    chroma: *mut u8,
    chroma_stride: usize,
) -> i32 {
    guard(|| {
        // SAFETY: the caller passes a live player or null.
        let player = unsafe { player.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        let frame = player
            .frames(side)?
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
/// `player` must be null or come from `tl_player_create` and not be used again.
pub unsafe extern "C" fn tl_player_destroy(player: *mut TlPlayer) {
    guard(|| {
        if !player.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(player) });
        }
        Ok(TL_OK)
    });
}
