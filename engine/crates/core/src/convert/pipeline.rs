// SPDX-License-Identifier: AGPL-3.0-only

use temperline_gpu::FilterBackend;
use temperline_model::Encoder;
use temperline_mp4::Sink;

use super::filter::{Filter, Filtered};
use super::mux::Muxer;
use super::{Progress, StageSafe};
use crate::{Checkpoints, Control, CoreError};

#[derive(Default)]
pub(crate) struct Spent {
    pub decode: f64,
    pub filter: f64,
    pub encode: f64,
    pub mux: f64,
    pub damaged: bool,
}

struct Consumer<'a, E, S: Sink, K, P> {
    muxer: &'a mut Muxer<E, S>,
    checkpoints: &'a mut K,
    progress: P,
    total: u64,
    spent: Spent,
}

impl<E: Encoder, S: Sink, K: Checkpoints, P: FnMut(Progress<'_>)> Consumer<'_, E, S, K, P> {
    async fn accept(&mut self, batch: Filtered) -> Result<(), CoreError> {
        self.spent.decode += batch.decode;
        self.spent.filter += batch.filter;
        self.spent.damaged |= batch.damaged;
        for mut frame in batch.frames {
            if self.muxer.is_chunk_due(&frame) {
                self.close_chunk(false).await?;
                self.muxer.reopen()?;
            }
            self.muxer.push(&mut frame)?;
            (self.progress)(Progress {
                frames_done: self.muxer.frames(),
                frames_total: self.total,
                frame: &frame,
            });
        }
        Ok(())
    }

    async fn close_chunk(&mut self, last: bool) -> Result<(), CoreError> {
        let (number, chunk) = self.muxer.close_chunk(last, self.spent.damaged)?;
        self.checkpoints
            .save(number, chunk.encode())
            .await
            .map_err(CoreError::Checkpoint)
    }

    async fn complete(mut self) -> Result<Spent, CoreError> {
        if self.muxer.is_chunked() {
            self.close_chunk(true).await?;
            self.muxer.drain_audio()?;
        } else {
            self.muxer.drain()?;
        }
        self.spent.encode = self.muxer.encode_seconds;
        self.spent.mux = self.muxer.mux_seconds;
        Ok(self.spent)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn run<B, E, S, K>(
    mut filter: Filter<B>,
    muxer: &mut Muxer<E, S>,
    checkpoints: &mut K,
    total: u64,
    control: &Control,
    progress: impl FnMut(Progress<'_>),
) -> Result<Spent, CoreError>
where
    B: FilterBackend + StageSafe,
    B::Image: StageSafe,
    B::Pending: StageSafe,
    E: Encoder,
    S: Sink,
    K: Checkpoints,
{
    use std::sync::mpsc::sync_channel;

    const BATCHES_IN_FLIGHT: usize = 2;
    let mut consumer = Consumer {
        muxer,
        checkpoints,
        progress,
        total,
        spent: Spent::default(),
    };
    std::thread::scope(|scope| {
        let (sender, receiver) = sync_channel(BATCHES_IN_FLIGHT);
        std::thread::Builder::new()
            .name("filter".into())
            .spawn_scoped(scope, move || {
                crate::block_on(async {
                    loop {
                        let batch = filter.next().await.transpose();
                        let Some(batch) = batch else { break };
                        let failed = batch.is_err();
                        if sender.send(batch).is_err() || failed {
                            break;
                        }
                    }
                });
            })
            .map_err(|_| CoreError::Pipeline)?;
        loop {
            crate::block_on(control.checkpoint())?;
            let Ok(batch) = receiver.recv() else { break };
            crate::block_on(consumer.accept(batch?))?;
        }
        Ok::<_, CoreError>(())
    })?;
    control.checkpoint().await?;
    consumer.complete().await
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn run<B, E, S, K>(
    mut filter: Filter<B>,
    muxer: &mut Muxer<E, S>,
    checkpoints: &mut K,
    total: u64,
    control: &Control,
    progress: impl FnMut(Progress<'_>),
) -> Result<Spent, CoreError>
where
    B: FilterBackend + StageSafe,
    B::Image: StageSafe,
    B::Pending: StageSafe,
    E: Encoder,
    S: Sink,
    K: Checkpoints,
{
    let mut consumer = Consumer {
        muxer,
        checkpoints,
        progress,
        total,
        spent: Spent::default(),
    };
    loop {
        control.checkpoint().await?;
        let Some(batch) = filter.next().await? else {
            break;
        };
        consumer.accept(batch).await?;
    }
    consumer.complete().await
}
