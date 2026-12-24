// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use temperline_gpu::{CpuBackend, DetailLevel, EngineConfiguration, EngineError, VideoEngine};
use temperline_model::{OutputFrame, Raster, ScanType, VideoFrame};

use super::footage::frame_period;

pub struct Picture {
    pub luma: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

pub fn configuration(source: Raster, output: Raster, scan: ScanType) -> EngineConfiguration {
    EngineConfiguration {
        source,
        output,
        scan,
        ten_bit: false,
        detail: DetailLevel::Off,
        draft: false,
        remaster: false,
    }
}

pub fn engine(configuration: EngineConfiguration) -> Result<VideoEngine<CpuBackend>, EngineError> {
    VideoEngine::new(CpuBackend::new(), configuration)
}

pub fn run(
    frames: &[VideoFrame],
    configuration: EngineConfiguration,
) -> Result<Vec<OutputFrame>, EngineError> {
    let mut engine = engine(configuration)?;
    let mut rendered = Vec::new();
    for frame in frames {
        rendered.extend(block_on(engine.process(frame, frame_period(), None))?);
    }
    rendered.extend(block_on(engine.finish(None))?);
    Ok(rendered)
}

pub fn picture(frame: &OutputFrame) -> Picture {
    Picture {
        luma: frame.luma.clone(),
        cb: frame.chroma.iter().step_by(2).copied().collect(),
        cr: frame.chroma.iter().skip(1).step_by(2).copied().collect(),
    }
}

pub fn pictures(frames: &[OutputFrame]) -> Vec<Picture> {
    frames.iter().map(picture).collect()
}

pub fn psnr(measured: &[u8], reference: &[u8]) -> f64 {
    let squared: f64 = measured
        .iter()
        .zip(reference)
        .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
        .sum();
    let error = squared / measured.len() as f64;
    if error == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / error).log10()
    }
}

pub fn mean(samples: &[u8]) -> f64 {
    samples.iter().map(|&sample| f64::from(sample)).sum::<f64>() / samples.len() as f64
}
