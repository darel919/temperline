// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::OutputFrame;

use super::VideoEngine;
use super::renderer::Queued;
use crate::{EngineError, FilterBackend};

impl<B: FilterBackend> VideoEngine<B> {
    pub(super) async fn complete(
        &mut self,
        queued: Vec<Queued<B::Pending>>,
        depth: usize,
    ) -> Result<Vec<OutputFrame>, EngineError> {
        self.pending.extend(queued);
        self.backend.submit();
        let ready = self.pending.len().saturating_sub(depth);
        let mut frames = Vec::with_capacity(ready);
        while frames.len() < ready {
            let Some(item) = self.pending.pop_front() else {
                break;
            };
            frames.push(
                item.read_back(&mut self.backend, &self.configuration)
                    .await?,
            );
        }
        Ok(frames)
    }

    pub(super) async fn single(
        &mut self,
        queued: Queued<B::Pending>,
    ) -> Result<OutputFrame, EngineError> {
        self.backend.submit();
        queued
            .read_back(&mut self.backend, &self.configuration)
            .await
    }
}
