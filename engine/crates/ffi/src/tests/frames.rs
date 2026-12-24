// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::*;

const WIDTH: usize = 64;
const HEIGHT: usize = 32;

#[test]
fn an_engine_renders_a_frame_into_the_callers_planes() {
    let configuration = TlConfiguration {
        source_width: WIDTH,
        source_height: HEIGHT,
        output_width: WIDTH,
        output_height: HEIGHT,
        scan: TL_SCAN_PROGRESSIVE,
        detail: TL_DETAIL_OFF,
        ten_bit: false,
        draft: false,
        remaster: false,
    };
    let luma = vec![100_u8; WIDTH * HEIGHT];
    let chroma = vec![128_u8; WIDTH * HEIGHT / 4];
    let input = TlFrameInput {
        luma: luma.as_ptr(),
        cb: chroma.as_ptr(),
        cr: chroma.as_ptr(),
        width: WIDTH,
        height: HEIGHT,
        time_numerator: 1,
        time_denominator: 25,
    };
    let time = || TlTime {
        numerator: 0,
        denominator: 1,
    };
    let mut engine = null_mut();
    let mut shown = time();
    let mut picture = vec![0_u8; WIDTH * HEIGHT];
    let mut colour = vec![0_u8; WIDTH * HEIGHT / 2];
    // SAFETY: every pointer refers to a live buffer of the announced size.
    unsafe {
        assert_eq!(tl_engine_create(&configuration, &mut engine), TL_OK);
        assert_eq!(tl_engine_render_original(engine, &input), TL_OK);
        assert_eq!(tl_engine_frame_count(engine), 1);
        let copied = tl_engine_copy_frame(
            engine,
            0,
            &mut shown,
            picture.as_mut_ptr(),
            WIDTH,
            colour.as_mut_ptr(),
            WIDTH,
        );
        assert_eq!(copied, TL_OK);
        tl_engine_destroy(engine);
    }
    assert_eq!((shown.numerator, shown.denominator), (1, 25));
    assert!(picture.iter().all(|&sample| sample.abs_diff(100) <= 1));
}

unsafe extern "C" fn count_release(context: *mut c_void) {
    // SAFETY: the context is the counter passed to `tl_video_open` below.
    unsafe { &*context.cast::<AtomicUsize>() }.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn garbage(_: *mut c_void, _: u64, target: *mut u8, count: usize) -> usize {
    // SAFETY: the engine passes a buffer of `count` bytes.
    unsafe { target.write_bytes(0x5A, count) };
    count
}

#[test]
fn bad_arguments_and_corrupt_input_report_a_code_and_release_the_context() {
    let releases = AtomicUsize::new(0);
    let context = (&raw const releases).cast_mut().cast::<c_void>();
    let mut reader = null_mut();
    let mut info = std::mem::MaybeUninit::<TlVideoInfo>::uninit();
    // SAFETY: null pointers are rejected by contract and the callbacks outlive the reader.
    unsafe {
        assert_eq!(tl_engine_create(null(), null_mut()), TL_INVALID_ARGUMENT);
        assert!(!CStr::from_ptr(tl_last_error_message()).is_empty());
        let status = tl_video_open(
            context,
            16,
            None,
            Some(count_release),
            0,
            false,
            0,
            &mut reader,
        );
        assert_eq!(status, TL_INVALID_ARGUMENT);
        let status = tl_video_open(
            context,
            4096,
            Some(garbage),
            Some(count_release),
            0,
            false,
            0,
            &mut reader,
        );
        assert_eq!(status, TL_OK);
        let status = tl_video_next(reader, info.as_mut_ptr());
        assert!(status == TL_END || status == TL_UNREADABLE);
        tl_video_close(reader);
    }
    assert_eq!(releases.load(Ordering::SeqCst), 2);
}
