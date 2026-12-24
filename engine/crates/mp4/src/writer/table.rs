// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Default)]
pub(crate) struct Runs<T>(pub Vec<(u32, T)>);

impl<T: PartialEq + Copy> Runs<T> {
    pub(crate) fn push(&mut self, count: u32, value: T) {
        match self.0.last_mut() {
            _ if count == 0 => {}
            Some(run) if run.1 == value => run.0 = run.0.saturating_add(count),
            _ => self.0.push((count, value)),
        }
    }
}

pub(crate) enum Sizes {
    Uniform { size: u32, count: u32 },
    Each(Vec<u32>),
}

impl Sizes {
    pub(crate) fn count(&self) -> u32 {
        match self {
            Self::Uniform { count, .. } => *count,
            Self::Each(sizes) => u32::try_from(sizes.len()).unwrap_or(u32::MAX),
        }
    }
}

pub(crate) struct Chunk {
    pub offset: u64,
    pub samples: u32,
}

pub(crate) struct SampleTable {
    pub sizes: Sizes,
    pub durations: Runs<u32>,
    pub composition: Runs<i32>,
    pub sync: Vec<u32>,
    pub chunks: Vec<Chunk>,
}

impl SampleTable {
    pub(crate) fn new(sizes: Sizes) -> Self {
        Self {
            sizes,
            durations: Runs::default(),
            composition: Runs::default(),
            sync: Vec::new(),
            chunks: Vec::new(),
        }
    }

    pub(crate) fn place(&mut self, offset: u64, samples: u32, extends_chunk: bool) {
        match self.chunks.last_mut() {
            Some(chunk) if extends_chunk => chunk.samples = chunk.samples.saturating_add(samples),
            _ => self.chunks.push(Chunk { offset, samples }),
        }
    }

    pub(crate) fn media_duration(&self) -> u64 {
        self.durations
            .0
            .iter()
            .map(|&(count, delta)| u64::from(count) * u64::from(delta))
            .sum()
    }
}
