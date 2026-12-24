// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use temperline_core::{ClipSettings, Control, CoreError};

use crate::support::{Scratch, clip, convert_fake, recording};

#[test]
fn cancelling_stops_the_conversion() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "long", 3)]).unwrap();
    let control = Control::new();
    let mut seen = 0;
    let outcome = convert_fake(
        &recording,
        &ClipSettings::default(),
        None,
        &control,
        |frames| {
            seen = frames;
            control.cancel();
        },
    );
    assert!(matches!(outcome, Err(CoreError::Cancelled)));
    assert!(seen < 20);
}

#[test]
fn a_paused_conversion_continues_after_resume() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "paused", 1)]).unwrap();
    let control = Control::new();
    let other = control.clone();
    let mut resumer = None;
    let (result, _) = convert_fake(
        &recording,
        &ClipSettings::default(),
        None,
        &control,
        |frames| {
            if frames == 1 {
                control.pause();
                let other = other.clone();
                resumer = Some(std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(100));
                    other.resume();
                }));
            }
        },
    )
    .unwrap();
    resumer.unwrap().join().unwrap();
    assert_eq!(result.frames, 50);
}
