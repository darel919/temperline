// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Rational;

use super::detail::DetailInput;
use super::motion::Reference;
use super::renderer::Queued;
use super::window::{REACH, Results};
use super::{Selection, VideoEngine};
use crate::{EngineError, FilterBackend};

impl<B: FilterBackend> VideoEngine<B> {
    pub(super) fn advance(
        &mut self,
        last: bool,
        limit: Option<Rational>,
    ) -> Result<Vec<Queued<B::Pending>>, EngineError> {
        let mut queued: Vec<Queued<B::Pending>> = Vec::new();
        loop {
            if self.first_pass < self.window.count()
                && (last || self.first_pass + REACH < self.window.count())
            {
                self.first_refinement(self.first_pass)?;
                self.first_pass += 1;
            } else if self.second_pass < self.first_pass
                && (last || self.second_pass + REACH < self.first_pass)
            {
                let item = self.emit(self.second_pass)?;
                let reached = limit.is_some_and(|limit| item.time() >= limit);
                queued.push(item);
                self.second_pass += 1;
                self.window.retire(self.second_pass.saturating_sub(REACH));
                if reached {
                    return Ok(queued);
                }
            } else {
                return Ok(queued);
            }
        }
    }

    fn first_refinement(&mut self, index: usize) -> Result<(), EngineError> {
        let mut results = self
            .window
            .field_mut(index)
            .and_then(|field| field.results.take())
            .ok_or(EngineError::RenderFailed)?;
        let outcome = self.refine_into(index, &mut results);
        if let Some(field) = self.window.field_mut(index) {
            field.results = Some(results);
        }
        outcome
    }

    fn refine_into(
        &mut self,
        index: usize,
        results: &mut Results<B::Image>,
    ) -> Result<(), EngineError> {
        let field = self.window.field(index).ok_or(EngineError::RenderFailed)?;
        let references: Vec<_> = self
            .window
            .neighbours(index)
            .into_iter()
            .map(|(other, distance)| Reference {
                layer: &other.guess,
                parity: other.parity,
                distance,
            })
            .collect();
        results.seeded.clear();
        results
            .seeded
            .extend(references.iter().map(|reference| reference.distance));
        self.motion.search(
            &mut self.backend,
            &field.guess,
            &references,
            Some(&mut results.vectors),
        );
        self.motion.fuse(
            &mut self.backend,
            &field.guess.set,
            field.parity,
            &references,
            Some(&results.vectors),
            &mut results.refined.set,
        );
        results.refined.build_pyramid(&mut self.backend);
        Ok(())
    }

    fn emit(&mut self, index: usize) -> Result<Queued<B::Pending>, EngineError> {
        let selection = self.reconstruct(index)?;
        let time = self
            .window
            .field(index)
            .ok_or(EngineError::RenderFailed)?
            .time;
        self.last = Some((selection, time));
        self.render(selection, time)
    }

    fn reconstruct(&mut self, index: usize) -> Result<Selection, EngineError> {
        let field = self.window.field(index).ok_or(EngineError::RenderFailed)?;
        let results = field.results.as_ref().ok_or(EngineError::RenderFailed)?;
        let neighbours = self.window.neighbours(index);
        let mut references = Vec::with_capacity(neighbours.len());
        for (other, distance) in neighbours {
            let layer = &other
                .results
                .as_ref()
                .ok_or(EngineError::RenderFailed)?
                .refined;
            references.push(Reference {
                layer,
                parity: other.parity,
                distance,
            });
        }
        let seeds: Vec<_> = references
            .iter()
            .filter_map(|reference| {
                let slot = results
                    .seeded
                    .iter()
                    .position(|&seeded| seeded == reference.distance)?;
                results.vectors.get(slot)
            })
            .collect();
        if seeds.len() == references.len() {
            self.motion
                .refine(&mut self.backend, &results.refined, &references, &seeds);
        } else {
            self.motion
                .search(&mut self.backend, &results.refined, &references, None);
        }
        let parity = field.parity;
        self.motion.fuse(
            &mut self.backend,
            &field.guess.set,
            parity,
            &references,
            None,
            &mut self.output,
        );
        let vectors: Vec<_> = self.motion.finest().collect();
        let mut selection = Selection::OUTPUT;
        if let Some(cleanup) = &mut self.cleanup {
            selection.steadied =
                cleanup.steady(&mut self.backend, &self.output, &references, &vectors);
        }
        if let Some(detail) = &mut self.detail {
            let luma = self.output.luma();
            let input = DetailInput {
                luma,
                parity,
                references: &references,
                vectors: &vectors,
            };
            detail.recover(&mut self.backend, &input);
            selection.recovered = true;
        }
        Ok(selection)
    }
}
