// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_model::Plane;

use super::window::{FieldUnit, FieldWindow, REACH, Results};
use crate::motion::{Pyramid, Ticket, Vectors, search, submit};
use crate::{EngineError, FilterBackend};

#[derive(Default)]
pub(crate) struct Tracked {
    pyramid: Arc<Pyramid>,
    searches: Vec<(i32, Ticket<Vectors>)>,
}

impl Tracked {
    fn follow(&mut self, distance: i32, current: &Tracked, reference: &Tracked) {
        let (current, reference) = (Arc::clone(&current.pyramid), Arc::clone(&reference.pyramid));
        let ticket = submit(move || search(&current, &reference));
        self.searches.push((distance, ticket));
    }
}

pub(crate) fn track<I>(window: &mut FieldWindow<I>, field: &mut FieldUnit<I>, luma: &Plane) {
    let tracked = &mut field.tracked;
    tracked.searches.clear();
    if Arc::get_mut(&mut tracked.pyramid).is_none() {
        tracked.pyramid = Arc::default();
    }
    if let Some(pyramid) = Arc::get_mut(&mut tracked.pyramid) {
        pyramid.build(&luma.samples, luma.width, luma.height, field.parity);
    }
    for back in 1..=REACH {
        let Some(earlier) = window
            .count()
            .checked_sub(back)
            .and_then(|index| window.field_mut(index))
            .filter(|earlier| earlier.shot == field.shot)
        else {
            break;
        };
        let mine = Tracked {
            pyramid: Arc::clone(&field.tracked.pyramid),
            searches: Vec::new(),
        };
        let theirs = Tracked {
            pyramid: Arc::clone(&earlier.tracked.pyramid),
            searches: Vec::new(),
        };
        earlier.tracked.follow(back as i32, &theirs, &mine);
        field.tracked.follow(-(back as i32), &mine, &theirs);
    }
}

pub(crate) fn collect<B: FilterBackend>(
    backend: &mut B,
    tracked: &mut Tracked,
    distances: impl Iterator<Item = i32>,
    results: &mut Results<B::Image>,
) -> Result<(), EngineError> {
    let (mut grain, mut count) = (0.0, 0.0);
    let targets = results.vectors.iter_mut().zip(&mut results.fitted);
    for (distance, (whole, fitted)) in distances.zip(targets) {
        let found = tracked
            .searches
            .iter()
            .position(|(known, _)| *known == distance)
            .map(|at| tracked.searches.swap_remove(at).1)
            .and_then(Ticket::wait)
            .ok_or(EngineError::RenderFailed)?;
        backend.write_vectors(&found.whole, whole);
        backend.write_vectors(&found.fitted, fitted);
        grain += found.grain;
        count += 1.0;
    }
    results.grain = if count > 0.0 { grain / count } else { 0.0 };
    Ok(())
}
