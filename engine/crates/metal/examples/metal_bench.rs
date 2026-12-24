// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(target_os = "macos")]
#[path = "../../wgpu/tests/support/mod.rs"]
mod support;

#[cfg(target_os = "macos")]
fn main() -> Result<(), temperline_gpu::EngineError> {
    use std::time::Instant;

    use support::{block_on, case, engine, frames, render, upscaled};
    use temperline_metal::MetalBackend;
    use temperline_model::Rational;

    const COUNT: usize = 600;
    let input = frames(12);
    let cases = [
        case("scaled", upscaled),
        case("remaster", |c| {
            upscaled(c);
            c.remaster = true;
        }),
    ];
    for case in cases {
        let mut engine = engine(MetalBackend::new()?, &case)?;
        render(&mut engine, &input)?;
        let start = Instant::now();
        let mut produced = 0;
        for index in 0..COUNT {
            let mut frame = input[index % input.len()].clone();
            frame.presentation_time = Rational::new(index as i64, 25);
            produced += block_on(engine.process(&frame, Rational::new(1, 25), None))?.len();
        }
        produced += block_on(engine.finish(None))?.len();
        let seconds = start.elapsed().as_secs_f64();
        println!(
            "{} metal: {produced} frames, {:.1} fps",
            case.name,
            produced as f64 / seconds
        );
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
