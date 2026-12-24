// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use temperline_core::{Recording, TryByteSource, Watched};

use crate::support::{Scratch, clip};

struct Card {
    bytes: Vec<u8>,
    removed: Arc<AtomicBool>,
}

impl TryByteSource for Card {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn try_read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, String> {
        if self.removed.load(Ordering::Relaxed) {
            return Err("the card was removed".into());
        }
        Ok(temperline_model::ByteSource::read_at(
            &self.bytes,
            offset,
            buffer,
        ))
    }
}

#[test]
fn a_failed_read_is_reported_and_not_taken_for_the_end_of_the_file() {
    let scratch = Scratch::new();
    let removed = Arc::new(AtomicBool::new(false));
    let source = Arc::new(Watched::new(Card {
        bytes: std::fs::read(clip(&scratch.0, "card", 1)).unwrap(),
        removed: removed.clone(),
    }));
    Recording::open(vec![source.clone()]).unwrap();
    assert_eq!(source.take_failure(), None);
    removed.store(true, Ordering::Relaxed);
    assert!(Recording::open(vec![source.clone()]).is_err());
    assert_eq!(
        source.take_failure().as_deref(),
        Some("the card was removed")
    );
    assert_eq!(source.take_failure(), None);
}
