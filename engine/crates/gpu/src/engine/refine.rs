// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Rational;

use super::detail::DetailInput;
use super::motion::{Reference, fuse_chroma, fuse_luma};
use super::renderer::Queued;
use super::tracking::collect;
use super::window::{FieldUnit, REACH, Results};
use super::{Selection, VideoEngine};
use crate::{EngineError, FilterBackend};

const SEARCH_LEAD: usize = 5;
const DETAIL_REFERENCES: [usize; 2] = [2 * REACH, 0];

fn guessed<I>(field: &FieldUnit<I>, distance: i32) -> Reference<'_, I> {
    Reference {
        planes: field.guess.refs(),
        parity: field.parity,
        distance,
    }
}

fn refined<I>(field: &FieldUnit<I>, distance: i32) -> Result<Reference<'_, I>, EngineError> {
    let results = field.results.as_ref().ok_or(EngineError::RenderFailed)?;
    let [_, cb, cr] = field.guess.refs();
    Ok(Reference {
        planes: [&results.refined, cb, cr],
        parity: field.parity,
        distance,
    })
}

impl<B: FilterBackend> VideoEngine<B> {
    pub(super) fn advance(
        &mut self,
        last: bool,
        limit: Option<Rational>,
    ) -> Result<Vec<Queued<B::Pending>>, EngineError> {
        let lead = REACH + SEARCH_LEAD;
        let mut queued: Vec<Queued<B::Pending>> = Vec::new();
        loop {
            if self.first_pass < self.window.count()
                && (last || self.first_pass + lead < self.window.count())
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
        let distances: Vec<_> = self
            .window
            .neighbours(index)
            .iter()
            .map(|(_, distance)| *distance)
            .collect();
        let field = self
            .window
            .field_mut(index)
            .ok_or(EngineError::RenderFailed)?;
        collect(
            &mut self.backend,
            &mut field.tracked,
            distances.into_iter(),
            results,
        )?;
        let field = self.window.field(index).ok_or(EngineError::RenderFailed)?;
        let references: Vec<_> = self
            .window
            .neighbours(index)
            .into_iter()
            .map(|(other, distance)| guessed(other, distance))
            .collect();
        fuse_luma(
            &mut self.backend,
            &field.guess,
            field.parity,
            &references,
            &results.vectors,
            &mut results.refined,
        );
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
        let references = self
            .window
            .neighbours(index)
            .into_iter()
            .map(|(other, distance)| refined(other, distance))
            .collect::<Result<Vec<_>, _>>()?;
        let parity = field.parity;
        let [luma, cb, cr] = &mut self.output.planes;
        fuse_luma(
            &mut self.backend,
            &field.guess,
            parity,
            &references,
            &results.fitted,
            luma,
        );
        fuse_chroma(
            &mut self.backend,
            &field.guess,
            parity,
            &references,
            &results.fitted,
            [cb, cr],
        );
        let vectors: Vec<_> = results.fitted.iter().take(references.len()).collect();
        let mut selection = Selection::OUTPUT;
        if let Some(cleanup) = &mut self.cleanup {
            selection.steadied =
                cleanup.steady(&mut self.backend, &self.output, &references, &vectors);
        }
        if let Some(detail) = &mut self.detail {
            let input = DetailInput {
                luma: self.output.luma(),
                parity,
                references: &references,
                vectors: &vectors,
            };
            detail.recover(&mut self.backend, &input, DETAIL_REFERENCES);
            selection.recovered = true;
        }
        Ok(selection)
    }
}
