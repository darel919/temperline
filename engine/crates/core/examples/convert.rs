// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(target_os = "macos")]
#[path = "../tests/core/disk.rs"]
mod disk;

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::Arc;
    use std::time::Instant;

    use temperline_core::{
        ClipSettings, Control, Conversion, OutputSettings, Recording, analyse, block_on, convert,
        no_hints,
    };
    use temperline_encode::VideoToolboxEncoder;
    use temperline_gpu::CpuBackend;
    use temperline_metal::MetalBackend;

    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let metal = match arguments
        .iter()
        .position(|argument| argument == "--backend")
    {
        Some(at) => {
            let name = arguments.drain(at..arguments.len().min(at + 2)).nth(1);
            match name.as_deref() {
                Some("metal") => true,
                Some("cpu") => false,
                _ => return Err("--backend takes cpu or metal".into()),
            }
        }
        None => false,
    };
    let [input, output] = arguments.as_slice() else {
        return Err("usage: convert [--backend cpu|metal] <input.mpg> <output.mp4>".into());
    };
    let control = Control::new();
    let started = Instant::now();
    let recording = Recording::open(vec![Arc::new(disk::DiskFile::open(input.as_ref())?)])?;
    let analysis = block_on(analyse(&recording, &mut no_hints, &control))?;
    let analysed = started.elapsed().as_secs_f64();
    let clip = ClipSettings::default();
    let request = Conversion {
        recording: &recording,
        analysis: &analysis,
        clip: &clip,
        output: OutputSettings::default(),
        recorded_at_unix_seconds: None,
        sample_seconds: None,
    };
    let sink = disk::DiskFile::create(output.as_ref())?;
    let encoder = VideoToolboxEncoder::new();
    let (result, _) = if metal {
        let backend = MetalBackend::new()?;
        block_on(convert(request, backend, encoder, sink, &control, |_| {}))?
    } else {
        let backend = CpuBackend::new();
        block_on(convert(request, backend, encoder, sink, &control, |_| {}))?
    };
    let seconds = result.seconds;
    println!(
        "frames {} hardware {}",
        result.frames, result.encoder.hardware
    );
    println!(
        "analyse {analysed:.2}s motion {:.2}s decode {:.2}s filter {:.2}s",
        seconds.motion, seconds.decode, seconds.filter
    );
    println!(
        "encode {:.2}s mux {:.2}s total {:.2}s",
        seconds.encode,
        seconds.mux,
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
