// SPDX-License-Identifier: AGPL-3.0-only

#[path = "../tests/support/mod.rs"]
mod support;

use std::time::Instant;

use support::{Case, block_on, case, engine, frames, render, upscaled};
use temperline_gpu::{CpuBackend, EngineError, FilterBackend};
use temperline_model::{Rational, VideoFrame};
use temperline_wgpu::WgpuBackend;

const WARM: usize = 24;

fn measure<B: FilterBackend>(
    backend: B,
    case: &Case,
    frames: &[VideoFrame],
    count: usize,
) -> Result<f64, EngineError> {
    let mut engine = engine(backend, case)?;
    render(&mut engine, &frames[..frames.len().min(WARM)])?;
    let start = Instant::now();
    let mut produced = 0;
    for index in 0..count {
        let mut frame = frames[index % frames.len()].clone();
        frame.presentation_time = Rational::new(index as i64, 25);
        produced += block_on(engine.process(&frame, Rational::new(1, 25), None))?.len();
    }
    produced += block_on(engine.finish(None))?.len();
    Ok(produced as f64 / start.elapsed().as_secs_f64())
}

fn main() -> Result<(), EngineError> {
    let frames = frames(12);
    let cases = [
        case("scaled", upscaled),
        case("remaster", |c| {
            upscaled(c);
            c.remaster = true;
        }),
    ];
    for case in cases {
        let backend = block_on(WgpuBackend::new())?;
        let name = backend.adapter_name().to_string();
        let gpu = measure(backend, &case, &frames, 300)?;
        println!("{} wgpu ({name}): {gpu:.1} fps", case.name);
        if std::env::args().any(|argument| argument == "--cpu") {
            let cpu = measure(CpuBackend::new(), &case, &frames, 40)?;
            println!("{} cpu: {cpu:.1} fps", case.name);
        }
    }
    Ok(())
}
