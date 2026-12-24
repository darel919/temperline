// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

mod support;

use support::{Case, block_on, case, engine, frames, render, upscaled};
use temperline_gpu::{CpuBackend, DetailLevel, EngineError};
use temperline_model::{OutputFrame, ScanType};
use temperline_wgpu::WgpuBackend;

const COUNT: usize = 12;

#[derive(Default, Clone, Copy)]
struct Difference {
    total: f64,
    squared: f64,
    count: usize,
}

impl Difference {
    fn add(&mut self, delta: f64) {
        self.total += delta.abs();
        self.squared += delta * delta;
        self.count += 1;
    }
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

fn differences(measured: &[OutputFrame], reference: &[OutputFrame]) -> [Difference; 3] {
    let mut planes = [Difference::default(); 3];
    for (a, b) in measured.iter().zip(reference) {
        assert_eq!(a.time, b.time);
        for (chroma, first, second) in [(false, &a.luma, &b.luma), (true, &a.chroma, &b.chroma)] {
            assert_eq!(first.len(), second.len());
            let pairs = decode(first, a.ten_bit)
                .into_iter()
                .zip(decode(second, b.ten_bit));
            for (index, (x, y)) in pairs.enumerate() {
                let plane = if chroma { 1 + index % 2 } else { 0 };
                planes[plane].add(x - y);
            }
        }
    }
    planes
}

fn check(case: Case) -> Result<(), EngineError> {
    let frames = frames(COUNT);
    let mut reference = engine(CpuBackend::new(), &case)?;
    let mut measured = engine(block_on(WgpuBackend::new())?, &case)?;
    let expected = render(&mut reference, &frames)?;
    let found = render(&mut measured, &frames)?;
    assert_eq!(found.len(), expected.len());
    let peak: f64 = if case.configuration.ten_bit {
        1023.0
    } else {
        255.0
    };
    for (plane, difference) in differences(&found, &expected).iter().enumerate() {
        let mean = difference.total / difference.count as f64;
        let error = difference.squared / difference.count as f64;
        let psnr = 10.0 * (peak * peak / error).log10();
        println!("{} plane {plane}: mean {mean:.4} psnr {psnr:.2}", case.name);
        assert!(mean < 0.5, "{} plane {plane} mean {mean}", case.name);
        assert!(psnr >= 45.0, "{} plane {plane} psnr {psnr}", case.name);
    }
    Ok(())
}

#[test]
fn deinterlace() -> Result<(), EngineError> {
    check(case("deinterlace", |_| {}))
}

#[test]
fn scaled_and_sharpened() -> Result<(), EngineError> {
    check(case("scaled", upscaled))
}

#[test]
fn colour_table() -> Result<(), EngineError> {
    check(Case {
        graded: true,
        ..case("colour", |_| {})
    })
}

#[test]
fn stabilisation_warp() -> Result<(), EngineError> {
    check(Case {
        stabilised: true,
        ..case("stabilised", |_| {})
    })
}

#[test]
fn remaster() -> Result<(), EngineError> {
    check(case("remaster", |c| {
        upscaled(c);
        c.remaster = true;
    }))
}

#[test]
fn draft() -> Result<(), EngineError> {
    check(case("draft", |c| c.draft = true))
}

#[test]
fn progressive() -> Result<(), EngineError> {
    check(case("progressive", |c| {
        upscaled(c);
        c.scan = ScanType::Progressive;
        c.detail = DetailLevel::Crisp;
    }))
}

#[test]
fn ten_bit_bottom_first() -> Result<(), EngineError> {
    check(case("tenbit", |c| {
        upscaled(c);
        c.scan = ScanType::BottomFirst;
        c.ten_bit = true;
    }))
}
