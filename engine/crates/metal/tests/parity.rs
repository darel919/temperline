// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

#[path = "../../wgpu/tests/support/mod.rs"]
mod support;

use std::path::PathBuf;

use support::{Case, block_on, case, engine, frames, render, upscaled};
use temperline_gpu::{CpuBackend, DetailLevel, EngineError};
use temperline_metal::MetalBackend;
use temperline_model::{OutputFrame, ScanType, VideoFrame};

const COUNT: usize = 12;

fn cases() -> [Case; 8] {
    [
        case("deinterlace", |_| {}),
        case("scaled", upscaled),
        Case {
            graded: true,
            ..case("colour", |_| {})
        },
        Case {
            stabilised: true,
            ..case("stabilised", |_| {})
        },
        case("remaster", |c| {
            upscaled(c);
            c.remaster = true;
        }),
        case("draft", |c| c.draft = true),
        case("progressive", |c| {
            upscaled(c);
            c.scan = ScanType::Progressive;
            c.detail = DetailLevel::Crisp;
        }),
        case("tenbit", |c| {
            upscaled(c);
            c.scan = ScanType::BottomFirst;
            c.ten_bit = true;
        }),
    ]
}

fn input(case: &Case) -> Vec<VideoFrame> {
    let mut input = frames(COUNT);
    if case.configuration.scan == ScanType::BottomFirst {
        input
            .iter_mut()
            .for_each(|frame| frame.top_field_first = false);
    }
    input
}

fn samples(frames: &[OutputFrame]) -> [Vec<u8>; 2] {
    [
        frames.iter().flat_map(|frame| frame.luma.clone()).collect(),
        frames
            .iter()
            .flat_map(|frame| frame.chroma.clone())
            .collect(),
    ]
}

fn decode(bytes: &[u8], ten_bit: bool) -> Vec<f64> {
    if ten_bit {
        bytes
            .chunks(2)
            .map(|pair| f64::from(u16::from_le_bytes([pair[0], pair[1]]) >> 6))
            .collect()
    } else {
        bytes.iter().map(|&byte| f64::from(byte)).collect()
    }
}

fn check(name: &str, ten_bit: bool, found: [Vec<u8>; 2], expected: [Vec<u8>; 2]) {
    let peak: f64 = if ten_bit { 1023.0 } else { 255.0 };
    for (plane, (found, expected)) in found.iter().zip(&expected).enumerate() {
        assert_eq!(found.len(), expected.len(), "{name} plane {plane}");
        let deltas: Vec<f64> = decode(found, ten_bit)
            .into_iter()
            .zip(decode(expected, ten_bit))
            .map(|(a, b)| a - b)
            .collect();
        let count = deltas.len() as f64;
        let mean = deltas.iter().map(|delta| delta.abs()).sum::<f64>() / count;
        let error = deltas.iter().map(|delta| delta * delta).sum::<f64>() / count;
        let psnr = 10.0 * (peak * peak / error).log10();
        let part = ["luma", "chroma"][plane];
        println!("{name} {part}: mean {mean:.4} psnr {psnr:.2}");
        assert!(mean < 0.5, "{name} {part} mean {mean}");
        assert!(psnr >= 45.0, "{name} {part} psnr {psnr}");
    }
}

fn metal(case: &Case) -> Result<Vec<OutputFrame>, EngineError> {
    render(&mut engine(MetalBackend::new()?, case)?, &input(case))
}

#[test]
fn matches_the_cpu_backend() -> Result<(), EngineError> {
    for case in cases() {
        let expected = render(&mut engine(CpuBackend::new(), &case)?, &input(&case))?;
        let found = metal(&case)?;
        let times = |frames: &[OutputFrame]| frames.iter().map(|f| f.time).collect::<Vec<_>>();
        assert_eq!(times(&found), times(&expected), "{}", case.name);
        check(
            case.name,
            case.configuration.ten_bit,
            samples(&found),
            samples(&expected),
        );
    }
    Ok(())
}

#[test]
#[ignore = "needs TEMPERLINE_SWIFT_DUMP from tools/swift-engine-dump"]
fn matches_the_swift_engine() -> Result<(), Box<dyn std::error::Error>> {
    let directory = PathBuf::from(std::env::var("TEMPERLINE_SWIFT_DUMP")?);
    for case in cases() {
        let dump = std::fs::read(directory.join(format!("{}.raw", case.name)))?;
        let found = metal(&case)?;
        let mut expected = [Vec::new(), Vec::new()];
        let mut rest = dump.as_slice();
        for frame in &found {
            for (plane, size) in expected
                .iter_mut()
                .zip([frame.luma.len(), frame.chroma.len()])
            {
                let (head, tail) = rest.split_at_checked(size).ok_or("short dump")?;
                plane.extend_from_slice(head);
                rest = tail;
            }
        }
        assert!(rest.is_empty(), "{} has more Swift frames", case.name);
        check(
            case.name,
            case.configuration.ten_bit,
            samples(&found),
            expected,
        );
    }
    Ok(())
}

#[test]
fn a_reused_engine_renders_the_same_bytes() -> Result<(), EngineError> {
    let case = cases()[4];
    let input = input(&case);
    let mut engine = engine(MetalBackend::new()?, &case)?;
    let first = render(&mut engine, &input)?;
    assert_eq!(first, render(&mut engine, &input)?);
    let still = block_on(engine.render_original(&input[0]))?;
    assert_eq!(block_on(engine.render_original(&input[0]))?, still);
    Ok(())
}
