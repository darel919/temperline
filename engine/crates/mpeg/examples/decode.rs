// SPDX-License-Identifier: AGPL-3.0-only

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::time::Instant;

use temperline_model::{ByteSource, FrameSource};
use temperline_mpeg::video::{ParallelVideoReader, VideoReader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let usage = "usage: decode <input.mpg> <threads, 0 for serial> [planes.yuv]";
    let input = arguments.next().ok_or(usage)?;
    let threads: usize = arguments.next().ok_or(usage)?.parse()?;
    let mut output = arguments
        .next()
        .map(|path| File::create(path).map(BufWriter::new))
        .transpose()?;
    let source: Arc<dyn ByteSource> = Arc::new(std::fs::read(input)?);
    let start = Instant::now();
    let mut reader: Box<dyn FrameSource> = if threads == 0 {
        Box::new(VideoReader::new(source)?)
    } else {
        Box::new(ParallelVideoReader::starting_at(source, 0, None, threads)?)
    };
    let mut frames = 0u32;
    while let Some(frame) = reader.next_frame()? {
        frames += 1;
        if let Some(output) = output.as_mut() {
            for plane in [&frame.luma, &frame.cb, &frame.cr] {
                output.write_all(&plane.samples)?;
            }
        }
    }
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "frames={frames} seconds={seconds} fps={}",
        f64::from(frames) / seconds
    );
    Ok(())
}
