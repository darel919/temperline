// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::{CString, c_void};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::status::{Failure, guard};
use crate::*;

struct Card {
    bytes: Vec<u8>,
    removed: AtomicBool,
    releases: AtomicUsize,
}

impl Card {
    fn holding(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            removed: AtomicBool::new(false),
            releases: AtomicUsize::new(0),
        }
    }

    fn source(&self) -> TlSource {
        TlSource {
            context: std::ptr::from_ref(self).cast_mut().cast(),
            length: self.bytes.len() as u64,
            read: Some(read),
            release: Some(release),
        }
    }
}

unsafe extern "C" fn read(context: *mut c_void, offset: u64, out: *mut u8, count: usize) -> usize {
    // SAFETY: the context is a `Card` that outlives its sources.
    let card = unsafe { &*context.cast::<Card>() };
    if card.removed.load(Ordering::SeqCst) {
        return TL_READ_ERROR;
    }
    let start = (offset as usize).min(card.bytes.len());
    let length = count.min(card.bytes.len() - start);
    // SAFETY: the engine passes a buffer of `count` bytes.
    unsafe { std::ptr::copy_nonoverlapping(card.bytes[start..].as_ptr(), out, length) };
    length
}

unsafe extern "C" fn release(context: *mut c_void) {
    // SAFETY: the context is a `Card` that outlives its sources.
    unsafe { &*context.cast::<Card>() }
        .releases
        .fetch_add(1, Ordering::SeqCst);
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("temperline-ffi-{}-{number}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn clip(directory: &Path, size: &str, rate: u32, target: &str) -> Vec<u8> {
    let path = directory.join(format!("{target}.mpg"));
    let video = format!("testsrc2=size={size}:rate={rate}:duration=1");
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-nostdin", "-f", "lavfi", "-i", &video])
        .args(["-f", "lavfi", "-i", "sine=sample_rate=48000:duration=1"])
        .args([
            "-ac",
            "2",
            "-vf",
            "tinterlace=interleave_top,fieldorder=tff",
        ])
        .args(["-pix_fmt", "yuv420p", "-target", target])
        .args(["-flags", "+ilme+ildct"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::read(path).unwrap()
}

fn pal(directory: &Path) -> Vec<u8> {
    clip(directory, "720x576", 50, "pal-dvd")
}

fn opened(cards: &[&Card]) -> (i32, *mut TlRecording) {
    let sources: Vec<TlSource> = cards.iter().map(|card| card.source()).collect();
    let mut recording = null_mut();
    // SAFETY: the array holds its announced sources and the cards outlive the recording.
    let status = unsafe { tl_recording_open(sources.as_ptr(), sources.len(), &mut recording) };
    (status, recording)
}

#[derive(Default)]
struct Seen {
    probes: usize,
    frames: u64,
    bytes: usize,
}

unsafe extern "C" fn hint(
    context: *mut c_void,
    frames: *const TlFrameInput,
    count: usize,
    hints: *mut TlSceneHints,
) {
    // SAFETY: the context is a `Seen`, and the hints and frames are live for this call.
    unsafe {
        (*context.cast::<Seen>()).probes += count;
        assert_eq!((*frames).width, 720);
        assert_eq!(tl_scene_hints_add_label(hints, c"snow".as_ptr()), TL_OK);
        assert_eq!(tl_scene_hints_set_faces(hints, 1, true, -0.1, 0.1), TL_OK);
    }
}

unsafe extern "C" fn shown(context: *mut c_void, progress: *const TlProgress) {
    // SAFETY: the context is a `Seen` and the progress is live for this call.
    let (seen, progress) = unsafe { (&mut *context.cast::<Seen>(), &*progress) };
    seen.frames = progress.frames_done;
    seen.bytes = progress.luma_length;
}

fn analysed(recording: *const TlRecording, seen: &mut Seen) -> (i32, *mut TlAnalysis) {
    let mut analysis = null_mut();
    let context = std::ptr::from_mut(seen).cast();
    // SAFETY: the recording is live and `seen` outlives the call.
    let status = unsafe { tl_analyse(recording, null(), context, Some(hint), &mut analysis) };
    (status, analysis)
}

fn request(path: &CString) -> TlConversionRequest {
    TlConversionRequest {
        clip: TlClipSettings {
            field_order: TL_FIELD_ORDER_AUTOMATIC,
            shape: TL_SHAPE_AUTOMATIC,
            amount: 100.0,
            brightness: 0.0,
            contrast: 0.0,
            warmth: 0.0,
            colour: 0.0,
            trim_start: 0.0,
            trim_end: 0.0,
            stabilisation: 0.0,
            has_trim_start: false,
            has_trim_end: false,
            has_stabilisation: false,
            auto_colour: true,
            remaster: true,
        },
        output: TlOutputSettings {
            codec: TL_CODEC_HEVC,
            size: TL_SIZE_ORIGINAL,
            detail: TL_DETAIL_NATURAL,
        },
        path: path.as_ptr(),
        recorded_at_unix_seconds: 1_344_000_000,
        sample_seconds: 0,
        has_recorded_at: true,
        has_sample_seconds: false,
    }
}

fn converted(
    recording: *const TlRecording,
    analysis: *const TlAnalysis,
    control: *const TlControl,
    path: &Path,
    seen: &mut Seen,
) -> (i32, Option<TlConversionResult>) {
    let path = CString::new(path.to_str().unwrap()).unwrap();
    let request = request(&path);
    let mut result = std::mem::MaybeUninit::uninit();
    let context = std::ptr::from_mut(seen).cast();
    // SAFETY: the handles are live, and the request and `seen` outlive the call.
    let status = unsafe {
        tl_convert(
            recording,
            analysis,
            &request,
            control,
            context,
            Some(shown),
            result.as_mut_ptr(),
        )
    };
    // SAFETY: a successful call wrote the result.
    let result = (status == TL_OK).then(|| unsafe { result.assume_init() });
    (status, result)
}

#[test]
fn a_recording_is_analysed_cached_and_converted_without_overwriting() {
    let scratch = Scratch::new();
    let card = Card::holding(pal(&scratch.0));
    let (status, recording) = opened(&[&card]);
    assert_eq!(status, TL_OK);
    let mut seen = Seen::default();
    let (status, analysis) = analysed(recording, &mut seen);
    assert_eq!(status, TL_OK);
    assert!(seen.probes > 0);
    let output = scratch.0.join("tape.mp4");
    // SAFETY: the handles are live and every buffer has its announced size.
    let restored = unsafe {
        let needed = tl_analysis_encode(analysis, null_mut(), 0);
        let mut stored = vec![0; needed];
        assert_eq!(
            tl_analysis_encode(analysis, stored.as_mut_ptr(), needed),
            needed
        );
        let mut restored = null_mut();
        assert_eq!(
            tl_analysis_decode(stored.as_ptr(), needed, &mut restored),
            TL_OK
        );
        let mut again = vec![0; needed];
        tl_analysis_encode(restored, again.as_mut_ptr(), needed);
        assert_eq!(again, stored);
        let mut rejected = null_mut();
        let cut = tl_analysis_decode(stored.as_ptr(), needed - 1, &mut rejected);
        assert_eq!(cut, TL_INVALID_ARGUMENT);
        tl_analysis_destroy(analysis);
        restored
    };
    let (status, result) = converted(recording, restored, null(), &output, &mut seen);
    assert_eq!(status, TL_OK);
    let result = result.unwrap();
    assert_eq!((result.frames, result.audio_channels), (50, 2));
    assert_eq!((seen.frames, seen.bytes), (50, 768 * 576 * 2));
    let movie = std::fs::read(&output).unwrap();
    let date = b"2012-08-03T13:20:00Z";
    assert!(movie.windows(date.len()).any(|window| window == date));
    let (status, _) = converted(recording, restored, null(), &output, &mut seen);
    assert_eq!(status, TL_OUTPUT_EXISTS);
    assert_eq!(std::fs::read(&output).unwrap(), movie);
    // SAFETY: each handle is destroyed once.
    unsafe {
        tl_analysis_destroy(restored);
        tl_recording_close(recording);
    }
    assert_eq!(card.releases.load(Ordering::SeqCst), 1);
}

#[test]
fn a_cancelled_or_removed_card_leaves_no_output() {
    let scratch = Scratch::new();
    let card = Card::holding(pal(&scratch.0));
    let (_, recording) = opened(&[&card]);
    let mut seen = Seen::default();
    let (_, analysis) = analysed(recording, &mut seen);
    let output = scratch.0.join("tape.mp4");
    let control = tl_control_create();
    // SAFETY: the control is live.
    unsafe { assert_eq!(tl_control_cancel(control), TL_OK) };
    let (status, _) = converted(recording, analysis, control, &output, &mut seen);
    assert_eq!(status, TL_CANCELLED);
    assert!(!output.exists());
    card.removed.store(true, Ordering::SeqCst);
    let (status, _) = converted(recording, analysis, null(), &output, &mut seen);
    assert_eq!(status, TL_READ_FAILED);
    assert!(!output.exists());
    card.removed.store(false, Ordering::SeqCst);
    let (status, _) = analysed(recording, &mut seen);
    assert_eq!(status, TL_READ_FAILED);
    // SAFETY: each handle is destroyed once.
    unsafe {
        tl_analysis_destroy(analysis);
        tl_recording_close(recording);
        tl_control_destroy(control);
    }
}

#[test]
fn unusable_sources_report_a_code_and_are_released() {
    let scratch = Scratch::new();
    let first = Card::holding(pal(&scratch.0));
    let other = Card::holding(clip(&scratch.0, "720x480", 60, "ntsc-dvd"));
    let (status, _) = opened(&[&first, &other]);
    assert_eq!(status, TL_MISMATCHED_PARTS);
    let garbage = Card::holding(vec![0x5A; 4096]);
    let (status, _) = opened(&[&garbage]);
    assert_eq!(status, TL_UNREADABLE);
    let removed = Card::holding(vec![0; 4096]);
    removed.removed.store(true, Ordering::SeqCst);
    let mut info = std::mem::MaybeUninit::uninit();
    // SAFETY: the source and the out pointer are live.
    let status = unsafe { tl_probe(&removed.source(), info.as_mut_ptr()) };
    assert_eq!(status, TL_READ_FAILED);
    for card in [&first, &other, &garbage, &removed] {
        assert_eq!(card.releases.load(Ordering::SeqCst), 1);
    }
    let full = Failure::writing(&std::io::ErrorKind::StorageFull.into());
    assert_eq!(guard(|| Err(full)), TL_DISK_FULL);
}

#[test]
fn a_player_serves_frames_and_sound_until_the_card_is_removed() {
    let scratch = Scratch::new();
    let card = Card::holding(pal(&scratch.0));
    let (_, recording) = opened(&[&card]);
    let mut seen = Seen::default();
    let (_, analysis) = analysed(recording, &mut seen);
    let wanted = request(&CString::default());
    let mut player = null_mut();
    let at = TlTime {
        numerator: 1,
        denominator: 2,
    };
    // SAFETY: every handle is live, every buffer has its announced size, and each is destroyed once.
    unsafe {
        assert_eq!(tl_player_create(recording, &mut player), TL_OK);
        tl_recording_close(recording);
        let mut change = std::mem::MaybeUninit::uninit();
        let status = tl_player_configure(
            player,
            analysis,
            &wanted.clip,
            &wanted.output,
            false,
            change.as_mut_ptr(),
        );
        assert_eq!(status, TL_OK);
        assert!(change.assume_init().rebuilt);
        assert_eq!(tl_player_still(player, at), TL_OK);
        for side in [TL_SIDE_BEFORE, TL_SIDE_AFTER] {
            assert_eq!(tl_player_frame_count(player, side), 1);
            let mut frame = std::mem::MaybeUninit::uninit();
            assert_eq!(tl_player_frame(player, side, 0, frame.as_mut_ptr()), TL_OK);
            let frame = frame.assume_init();
            assert_eq!((frame.width, frame.height), (768, 576));
            let mut luma = vec![0; frame.width * frame.height];
            let mut chroma = vec![0; frame.width * frame.height / 2];
            let mut time = std::mem::MaybeUninit::uninit();
            let status = tl_player_copy_frame(
                player,
                side,
                0,
                time.as_mut_ptr(),
                luma.as_mut_ptr(),
                frame.width,
                chroma.as_mut_ptr(),
                frame.width,
            );
            assert_eq!(status, TL_OK);
        }
        assert_eq!(tl_player_start(player, at), TL_OK);
        assert_eq!(tl_player_step(player), TL_OK);
        let mut packet = std::mem::MaybeUninit::uninit();
        assert_eq!(
            tl_player_next_audio(player, at, packet.as_mut_ptr()),
            TL_END
        );
        let later = TlTime {
            numerator: 2,
            denominator: 1,
        };
        assert_eq!(
            tl_player_next_audio(player, later, packet.as_mut_ptr()),
            TL_OK
        );
        let packet = packet.assume_init();
        assert_eq!((packet.codec, packet.channels), (TL_AUDIO_AC3, 2));
        assert_eq!(packet.samples, 1536);
        card.removed.store(true, Ordering::SeqCst);
        assert_eq!(tl_player_still(player, at), TL_READ_FAILED);
        assert_eq!(tl_player_step(player), TL_READ_FAILED);
        assert_eq!(tl_player_stop(player), TL_OK);
        tl_player_destroy(player);
        tl_analysis_destroy(analysis);
    }
    assert_eq!(card.releases.load(Ordering::SeqCst), 1);
}
