// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;

use temperline_model::Rational;

use super::planes::{MAXIMUM_REFERENCES, PlaneSet, vector_image};
use super::tracking::Tracked;
use crate::{Channels, EngineError, FilterBackend};

pub(crate) const REACH: usize = 3;
const OFFSETS: [i32; MAXIMUM_REFERENCES] = [-1, 1, -2, 2, -3, 3];

pub(crate) struct Results<I> {
    pub refined: I,
    pub vectors: Vec<I>,
    pub fitted: Vec<I>,
    pub grain: f32,
}

pub(crate) struct FieldUnit<I> {
    pub guess: PlaneSet<I>,
    pub results: Option<Results<I>>,
    pub parity: usize,
    pub index: usize,
    pub shot: u64,
    pub time: Rational,
    pub tracked: Tracked,
}

impl<I> FieldUnit<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        width: usize,
        height: usize,
    ) -> Result<Self, EngineError> {
        let mut vectors = || {
            (0..MAXIMUM_REFERENCES)
                .map(|_| vector_image(backend, width, height))
                .collect::<Result<Vec<_>, _>>()
        };
        let (whole, fitted) = (vectors()?, vectors()?);
        let results = Results {
            refined: backend.create_image(width, height, Channels::One)?,
            vectors: whole,
            fitted,
            grain: 0.0,
        };
        let guess = PlaneSet::new(backend, width, height)?;
        Ok(Self {
            guess,
            results: Some(results),
            parity: 0,
            index: 0,
            shot: 0,
            time: Rational::ZERO,
            tracked: Tracked::default(),
        })
    }
}

pub(crate) struct FieldWindow<I> {
    fields: VecDeque<FieldUnit<I>>,
    spare: Vec<FieldUnit<I>>,
    count: usize,
}

impl<I> FieldWindow<I> {
    pub fn new() -> Self {
        Self {
            fields: VecDeque::new(),
            spare: Vec::new(),
            count: 0,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn recycled(&mut self) -> Option<FieldUnit<I>> {
        self.spare.pop()
    }

    pub fn append(&mut self, mut field: FieldUnit<I>) {
        field.index = self.count;
        self.fields.push_back(field);
        self.count += 1;
    }

    fn position(&self, index: usize) -> Option<usize> {
        let first = self.fields.front()?.index;
        index
            .checked_sub(first)
            .filter(|offset| *offset < self.fields.len())
    }

    pub fn field(&self, index: usize) -> Option<&FieldUnit<I>> {
        self.position(index)
            .and_then(|offset| self.fields.get(offset))
    }

    pub fn field_mut(&mut self, index: usize) -> Option<&mut FieldUnit<I>> {
        self.position(index)
            .and_then(|offset| self.fields.get_mut(offset))
    }

    pub fn neighbours(&self, index: usize) -> Vec<(&FieldUnit<I>, i32)> {
        let Some(centre) = self.field(index) else {
            return Vec::new();
        };
        OFFSETS
            .iter()
            .filter_map(|&distance| {
                let other = index.checked_add_signed(distance as isize)?;
                let field = self
                    .field(other)
                    .filter(|field| field.shot == centre.shot)?;
                Some((field, distance))
            })
            .collect()
    }

    pub fn retire(&mut self, before: usize) {
        while self
            .fields
            .front()
            .is_some_and(|field| field.index < before)
        {
            self.spare.extend(self.fields.pop_front());
        }
    }

    pub fn clear(&mut self) {
        self.spare.extend(self.fields.drain(..));
        self.count = 0;
    }
}
