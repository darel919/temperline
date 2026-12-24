// SPDX-License-Identifier: AGPL-3.0-only

pub mod support;

use support::footage::{PAL, chart, frame_period};
use support::render::{block_on, configuration, engine, run};
use temperline_gpu::{EngineConfiguration, EngineError};
use temperline_model::{OutputFrame, Raster, Rational, ScanType};

fn fiftieths(count: i64) -> Vec<Rational> {
    (0..count).map(|index| Rational::new(index, 50)).collect()
}

fn times(frames: &[OutputFrame]) -> Vec<Rational> {
    frames.iter().map(|frame| frame.time).collect()
}

fn small(scan: ScanType) -> EngineConfiguration {
    let raster = Raster::new(352, 480);
    configuration(raster, raster, scan)
}

#[test]
fn interlaced_input_yields_two_frames_per_input_frame() -> Result<(), EngineError> {
    for scan in [ScanType::TopFirst, ScanType::BottomFirst] {
        let input = chart(Raster::new(352, 480), 10, 3);
        let rendered = run(&input, small(scan))?;
        assert_eq!(times(&rendered), fiftieths(20));
    }
    Ok(())
}

#[test]
fn a_reset_engine_shows_nothing_from_before_the_jump() -> Result<(), EngineError> {
    let mut engine = engine(small(ScanType::TopFirst))?;
    let input = chart(Raster::new(352, 480), 10, 3);
    for frame in &input[5..] {
        block_on(engine.process(frame, frame_period(), None))?;
    }
    engine.reset();
    let mut rendered = Vec::new();
    for frame in &input[..5] {
        rendered.extend(block_on(engine.process(frame, frame_period(), None))?);
    }
    rendered.extend(block_on(engine.finish(None))?);
    assert_eq!(times(&rendered), fiftieths(10));
    Ok(())
}

#[test]
fn a_draft_shows_both_fields_without_waiting_for_later_frames() -> Result<(), EngineError> {
    let mut engine = engine(EngineConfiguration {
        draft: true,
        ..small(ScanType::TopFirst)
    })?;
    let input = chart(Raster::new(352, 480), 1, 3);
    let rendered = block_on(engine.process(&input[0], frame_period(), None))?;
    assert_eq!(times(&rendered), fiftieths(2));
    assert!(block_on(engine.finish(None))?.is_empty());
    Ok(())
}

#[test]
fn progressive_input_passes_one_for_one() -> Result<(), EngineError> {
    let input = chart(Raster::new(352, 480), 10, 3);
    let rendered = run(&input, small(ScanType::Progressive))?;
    let expected: Vec<_> = input.iter().map(|frame| frame.presentation_time).collect();
    assert_eq!(times(&rendered), expected);
    Ok(())
}

#[test]
fn identical_input_renders_identical_bytes() -> Result<(), EngineError> {
    let input = chart(Raster::new(352, 480), 8, 3);
    let first = run(&input, small(ScanType::BottomFirst))?;
    assert_eq!(first, run(&input, small(ScanType::BottomFirst))?);
    Ok(())
}

#[test]
fn renders_every_output_size() -> Result<(), EngineError> {
    let sizes = [
        (PAL, Raster::new(768, 576)),
        (PAL, Raster::new(1440, 1080)),
        (PAL, Raster::new(1920, 1080)),
        (Raster::new(720, 480), Raster::new(720, 540)),
        (Raster::new(720, 480), Raster::new(1280, 720)),
    ];
    for (source, output) in sizes {
        let rendered = run(
            &chart(source, 2, 3),
            configuration(source, output, ScanType::TopFirst),
        )?;
        assert_eq!(rendered.len(), 4);
        for frame in rendered {
            assert_eq!(frame.size, output);
            assert_eq!(frame.luma.len(), output.width * output.height);
            assert_eq!(frame.chroma.len(), output.width * output.height / 2);
        }
    }
    Ok(())
}

#[test]
fn ten_bit_output_holds_ten_bit_codes_in_the_high_bits() -> Result<(), EngineError> {
    let raster = Raster::new(352, 480);
    let input = chart(raster, 2, 3);
    let eight = run(&input, small(ScanType::TopFirst))?;
    let ten = run(
        &input,
        EngineConfiguration {
            ten_bit: true,
            ..small(ScanType::TopFirst)
        },
    )?;
    assert_eq!(ten[0].luma.len(), 2 * eight[0].luma.len());
    for (pair, &code) in ten[0].luma.chunks(2).zip(&eight[0].luma) {
        let value = u16::from_le_bytes([pair[0], pair[1]]);
        assert_eq!(value & 63, 0);
        assert!((i32::from(value >> 6) - i32::from(code) * 4).abs() <= 8);
    }
    Ok(())
}

#[test]
fn output_does_not_depend_on_where_decoding_started() -> Result<(), EngineError> {
    let input = chart(Raster::new(352, 480), 20, 3);
    let settings = EngineConfiguration {
        remaster: true,
        ..small(ScanType::TopFirst)
    };
    let whole = run(&input, settings)?;
    let resumed = run(&input[4..], settings)?;
    let settled = |frames: &[OutputFrame]| {
        let from = Rational::new(20, 50);
        frames
            .iter()
            .filter(|frame| frame.time >= from)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(settled(&resumed), settled(&whole));
    Ok(())
}

#[test]
fn mismatched_frames_and_sizes_are_rejected() -> Result<(), EngineError> {
    let mut engine = engine(small(ScanType::TopFirst))?;
    let wrong = chart(PAL, 1, 0);
    let outcome = block_on(engine.process(&wrong[0], frame_period(), None));
    assert_eq!(outcome.err(), Some(EngineError::InvalidFrame));
    let odd = Raster::new(353, 480);
    let rejected = support::render::engine(configuration(odd, odd, ScanType::TopFirst));
    assert_eq!(rejected.err(), Some(EngineError::UnsupportedConfiguration));
    Ok(())
}
