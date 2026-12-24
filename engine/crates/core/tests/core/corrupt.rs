// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_core::{ClipSettings, Control, Recording};
use temperline_model::ByteSource;

use crate::support::{Scratch, clip, convert_fake, recording};

#[test]
fn junk_input_fails_that_clip_with_an_error() {
    let junk: Vec<u8> = (0..200_000_u32)
        .map(|value| (value.wrapping_mul(31) >> 3) as u8)
        .collect();
    for bytes in [Vec::new(), junk] {
        assert!(Recording::open(vec![Arc::new(bytes) as Arc<dyn ByteSource>]).is_err());
    }
}

#[test]
fn damaged_and_cut_off_input_never_panics_and_leaves_other_clips_working() {
    let scratch = Scratch::new();
    let good = clip(&scratch.0, "good", 1);
    let mut bytes = std::fs::read(&good).unwrap();
    bytes.truncate(bytes.len() * 3 / 4);
    for value in bytes.iter_mut().skip(100_000).step_by(997) {
        *value ^= 0x5A;
    }
    let bad = scratch.0.join("bad.mpg");
    std::fs::write(&bad, bytes).unwrap();
    if let Ok(damaged) = recording(&[bad]) {
        let _ = convert_fake(
            &damaged,
            &ClipSettings::default(),
            None,
            &Control::new(),
            |_| {},
        );
    }
    let healthy = recording(&[good]).unwrap();
    assert!(
        convert_fake(
            &healthy,
            &ClipSettings::default(),
            None,
            &Control::new(),
            |_| {}
        )
        .is_ok()
    );
}
