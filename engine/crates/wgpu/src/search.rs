// SPDX-License-Identifier: AGPL-3.0-only

use temperline_gpu::{SearchMode, SearchParameters};

use crate::WgpuBackend;
use crate::image::WgpuImage;
use crate::kernel::Kernel;
use crate::recorder::{Parameters, parameters};

const BATCH: usize = 4;

struct Job {
    reference: WgpuImage,
    seeds: Option<WgpuImage>,
    vectors: WgpuImage,
}

struct Shared {
    current: WgpuImage,
    settings: SearchParameters,
    seeded: bool,
}

#[derive(Default)]
pub(crate) struct SearchBatch {
    shared: Option<Shared>,
    jobs: Vec<Job>,
}

impl SearchBatch {
    fn accepts(&self, next: &Shared, job: &Job) -> bool {
        let Some(shared) = &self.shared else {
            return true;
        };
        let written =
            |image: &WgpuImage| self.jobs.iter().any(|other| other.vectors.id == image.id);
        let size = |image: &WgpuImage| (image.width, image.height);
        self.jobs.len() < BATCH
            && shared.current.id == next.current.id
            && shared.settings == next.settings
            && shared.seeded == next.seeded
            && self
                .jobs
                .iter()
                .all(|other| size(&other.vectors) == size(&job.vectors))
            && !written(&job.reference)
            && !written(&job.vectors)
            && !job.seeds.as_ref().is_some_and(written)
    }
}

fn search_values(shared: &Shared, count: usize) -> Parameters {
    let settings = shared.settings;
    let mode = match settings.mode {
        SearchMode::Coarsest => 0.0,
        SearchMode::Descend => 1.0,
        SearchMode::Refine => 2.0,
    };
    parameters(&[
        [
            mode,
            settings.integer_steps as f32,
            settings.fractional_steps as f32,
            settings.penalty,
        ],
        [f32::from(u8::from(shared.seeded)), count as f32, 0.0, 0.0],
    ])
}

impl WgpuBackend {
    pub(crate) fn queue_search(
        &mut self,
        current: &WgpuImage,
        reference: &WgpuImage,
        seeds: Option<&WgpuImage>,
        settings: &SearchParameters,
        vectors: &WgpuImage,
    ) {
        let shared = Shared {
            current: current.clone(),
            settings: *settings,
            seeded: seeds.is_some(),
        };
        let job = Job {
            reference: reference.clone(),
            seeds: seeds.cloned(),
            vectors: vectors.clone(),
        };
        if !self.searches.accepts(&shared, &job) {
            self.run_searches();
        }
        self.searches.shared = Some(shared);
        self.searches.jobs.push(job);
    }

    pub(crate) fn run_searches(&mut self) {
        let Some(shared) = self.searches.shared.take() else {
            return;
        };
        let values = search_values(&shared, self.searches.jobs.len());
        let mut inputs = [&self.dummy; 1 + 2 * BATCH];
        inputs[0] = &shared.current;
        let mut targets = Vec::with_capacity(BATCH);
        for (slot, job) in self.searches.jobs.iter().enumerate() {
            inputs[1 + slot] = &job.reference;
            inputs[1 + BATCH + slot] = job.seeds.as_ref().unwrap_or(&self.dummy);
            targets.push(&job.vectors);
        }
        self.recorder
            .run(&self.gpu, Kernel::Search, &inputs, &values, &targets);
        self.searches.jobs.clear();
    }
}
