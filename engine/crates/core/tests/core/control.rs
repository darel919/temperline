// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use temperline_core::{
    ClipSettings, Control, CoreError, MotionCache, analyse, analyse_motion, block_on, no_hints,
};

use crate::support::{Scratch, clip, recording};

fn cancelling_after(checks: u32) -> (Control, Arc<AtomicU32>) {
    let control = Control::new();
    let seen = Arc::new(AtomicU32::new(0));
    let (counter, target) = (seen.clone(), control.clone());
    control.watch(move || {
        if counter.fetch_add(1, Ordering::Relaxed) + 1 == checks {
            target.cancel();
        }
    });
    (control, seen)
}

#[test]
fn a_stop_is_noticed_during_analysis_and_stabilisation() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "stop", 2)]).unwrap();
    let (control, seen) = cancelling_after(2);
    let analysed = block_on(analyse(&recording, &mut no_hints, &control));
    assert!(matches!(analysed, Err(CoreError::Cancelled)));
    assert_eq!(seen.load(Ordering::Relaxed), 2);
    control.unwatch();
    let (control, seen) = cancelling_after(3);
    let measured = block_on(analyse_motion(&recording, recording.info(), &control));
    assert!(matches!(measured, Err(CoreError::Cancelled)));
    assert_eq!(seen.load(Ordering::Relaxed), 3);
    control.unwatch();
}

#[test]
fn cached_motion_belongs_to_one_field_order_and_shape() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "motion", 1)]).unwrap();
    let top = ClipSettings::default().applied(recording.info());
    let mut cache = MotionCache::default();
    let measured = block_on(analyse_motion(&recording, &top, &Control::new())).unwrap();
    cache.insert(&top, measured);
    assert!(cache.get(&top).is_some());
    let mut bottom = top.clone();
    bottom.scan = temperline_model::ScanType::BottomFirst;
    assert!(cache.get(&bottom).is_none());
    let mut narrow = top.clone();
    narrow.shape = temperline_model::DisplayShape::FourByThree;
    assert_eq!(cache.get(&narrow).is_none(), top.shape != narrow.shape);
}
