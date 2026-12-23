// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::{Mutex, PoisonError};

use temperline_model::ByteSource;

pub trait TryByteSource: Send + Sync {
    fn size(&self) -> u64;

    fn try_read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, String>;
}

pub struct Watched<S> {
    source: S,
    failure: Mutex<Option<String>>,
}

impl<S: TryByteSource> Watched<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            failure: Mutex::new(None),
        }
    }

    pub fn take_failure(&self) -> Option<String> {
        self.failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl<S: TryByteSource> ByteSource for Watched<S> {
    fn len(&self) -> u64 {
        self.source.size()
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        self.source
            .try_read_at(offset, buffer)
            .unwrap_or_else(|error| {
                self.failure
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_or_insert(error);
                0
            })
    }
}
