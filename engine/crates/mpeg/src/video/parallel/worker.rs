// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};

use temperline_model::MediaError;

use super::message::{Batch, Input, Job, Output};
use crate::video::decoder::{DecodedFrame, VideoDecoder};

struct Cancelled;

pub(super) fn run(jobs: Arc<Mutex<Receiver<Job>>>) {
    let mut decoder = VideoDecoder::default();
    let mut frames = VecDeque::new();
    loop {
        let job = jobs.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok(job) = job else {
            return;
        };
        decoder.restart();
        frames.clear();
        let last = match decode(&mut decoder, &mut frames, &job) {
            Ok(Ok(())) => Output::Done,
            Ok(Err(error)) => Output::Failed(error),
            Err(Cancelled) => continue,
        };
        if send(&mut decoder, &mut frames, &job.output).is_ok() {
            drop(job.output.send(last));
        }
    }
}

fn decode(
    decoder: &mut VideoDecoder,
    frames: &mut VecDeque<DecodedFrame>,
    job: &Job,
) -> Result<Result<(), MediaError>, Cancelled> {
    loop {
        let result = match job.input.recv().map_err(|_| Cancelled)? {
            Input::Units(batch) => consume(decoder, frames, &batch, &job.output)?,
            Input::EndOfChunk => return Ok(decoder.finish_picture()),
            Input::EndOfStream => return Ok(decoder.flush()),
            Input::Abandon => return Ok(Ok(())),
        };
        if result.is_err() {
            return Ok(result);
        }
    }
}

fn consume(
    decoder: &mut VideoDecoder,
    frames: &mut VecDeque<DecodedFrame>,
    batch: &Batch,
    output: &SyncSender<Output>,
) -> Result<Result<(), MediaError>, Cancelled> {
    for unit in batch.units() {
        if let Err(error) = decoder.consume(unit.code, unit.body, unit.pts) {
            return Ok(Err(error));
        }
        send(decoder, frames, output)?;
    }
    Ok(Ok(()))
}

fn send(
    decoder: &mut VideoDecoder,
    frames: &mut VecDeque<DecodedFrame>,
    output: &SyncSender<Output>,
) -> Result<(), Cancelled> {
    frames.extend(std::iter::from_fn(|| decoder.take_frame()));
    let rate = decoder.sequence.frame_rate();
    for frame in frames.drain(..) {
        output
            .send(Output::Frame(frame, rate))
            .map_err(|_| Cancelled)?;
    }
    Ok(())
}
