// SPDX-License-Identifier: AGPL-3.0-only

mod message;
mod picture_info;
mod split;
mod worker;

use std::sync::mpsc::{Receiver, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{Builder, JoinHandle};

use temperline_model::{ByteSource, FrameSource, MediaError, VideoFrame};

use self::message::Output;
use super::clock::Clock;
use super::stream::ElementaryStream;

const MAXIMUM_THREADS: usize = 4;

pub struct ParallelVideoReader {
    order: Option<Receiver<Receiver<Output>>>,
    chunk: Option<Receiver<Output>>,
    threads: Vec<JoinHandle<()>>,
    clock: Clock,
}

impl ParallelVideoReader {
    pub fn new(source: Arc<dyn ByteSource>) -> Result<Self, MediaError> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        Self::starting_at(source, 0, None, threads)
    }

    pub fn starting_at(
        source: Arc<dyn ByteSource>,
        position: u64,
        origin: Option<i64>,
        threads: usize,
    ) -> Result<Self, MediaError> {
        if source.is_empty() {
            return Err(MediaError::Unreadable);
        }
        let workers = threads.clamp(1, MAXIMUM_THREADS);
        let (jobs, job_end) = channel();
        let (order, order_end) = sync_channel(workers);
        let job_end = Arc::new(Mutex::new(job_end));
        let mut reader = Self {
            order: Some(order_end),
            chunk: None,
            threads: Vec::new(),
            clock: Clock::new(origin),
        };
        for _ in 0..workers {
            let job_end = job_end.clone();
            reader.spawn(move || worker::run(job_end))?;
        }
        let stream = ElementaryStream::new(source, position);
        reader.spawn(move || split::run(stream, jobs, order))?;
        Ok(reader)
    }

    fn spawn(&mut self, work: impl FnOnce() + Send + 'static) -> Result<(), MediaError> {
        let handle = Builder::new()
            .name("mpeg-decode".into())
            .spawn(work)
            .map_err(|_| MediaError::Unreadable)?;
        self.threads.push(handle);
        Ok(())
    }

    fn stop(&mut self) {
        self.order = None;
        self.chunk = None;
    }
}

impl FrameSource for ParallelVideoReader {
    fn next_frame(&mut self) -> Result<Option<VideoFrame>, MediaError> {
        loop {
            if self.chunk.is_none() {
                self.chunk = self.order.as_ref().and_then(|order| order.recv().ok());
            }
            let Some(chunk) = self.chunk.as_ref() else {
                return Ok(None);
            };
            match chunk.recv() {
                Ok(Output::Frame(decoded, rate)) => {
                    return Ok(Some(self.clock.stamp(decoded, rate)));
                }
                Ok(Output::Done) => self.chunk = None,
                Ok(Output::Failed(error)) => {
                    self.stop();
                    return Err(error);
                }
                Err(_) => {
                    self.stop();
                    return Err(MediaError::Unreadable);
                }
            }
        }
    }
}

impl Drop for ParallelVideoReader {
    fn drop(&mut self) {
        self.stop();
        for thread in self.threads.drain(..) {
            drop(thread.join());
        }
    }
}
