// SPDX-License-Identifier: AGPL-3.0-only

#[path = "../tests/support/mod.rs"]
pub mod support;

use std::time::Instant;

use support::footage::{PAL, chart, plane, video_frame};
use support::render::{configuration, run};
use temperline_gpu::{DetailLevel, EngineConfiguration};
use temperline_model::{Plane, Raster, ScanType, VideoFrame};

const HD: Raster = Raster::new(1280, 720);

fn cut(samples: &[u8], width: usize, height: usize) -> Plane {
    plane(width, height, |x, y| samples[y * width + x])
}

fn decoded(bytes: &[u8]) -> Vec<VideoFrame> {
    let (width, height) = (PAL.width, PAL.height);
    let luma = width * height;
    bytes
        .chunks_exact(luma * 3 / 2)
        .enumerate()
        .map(|(index, frame)| {
            let (first, rest) = frame.split_at(luma);
            let (cb, cr) = rest.split_at(luma / 4);
            video_frame(
                cut(first, width, height),
                cut(cb, width / 2, height / 2),
                cut(cr, width / 2, height / 2),
                index,
            )
        })
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let frames = match std::env::args().nth(1) {
        Some(path) => decoded(&std::fs::read(path)?),
        None => chart(PAL, 50, 3),
    };
    for remaster in [true, false] {
        let settings = EngineConfiguration {
            detail: DetailLevel::Natural,
            remaster,
            ..configuration(PAL, HD, ScanType::TopFirst)
        };
        let started = Instant::now();
        let rendered = run(&frames, settings)?;
        let seconds = started.elapsed().as_secs_f64();
        println!(
            "remaster {remaster}: {} frames in {seconds:.2} s, {:.1} fps",
            rendered.len(),
            rendered.len() as f64 / seconds
        );
    }
    Ok(())
}
