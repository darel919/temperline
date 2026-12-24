// SPDX-License-Identifier: AGPL-3.0-only

use std::cell::Cell;
use std::sync::Arc;

use temperline_analysis::SizeSetting;
use temperline_core::{
    ClipSettings, Control, OutputSettings, Player, PlayerSettings, StoredMotion, analyse_motion,
    block_on, thumbnail,
};
use temperline_gpu::CpuBackend;
use temperline_model::DisplayShape;
use temperline_model::{Raster, Rational};

use crate::support::{Scratch, analysis_of, clip, recording, small_output};

#[test]
fn a_session_shows_stills_plays_to_the_end_and_takes_new_settings() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "tape", 3)]).unwrap();
    let analysis = analysis_of(&recording);
    let mut settings = ClipSettings::default();
    let mut player = Player::new(recording.clone(), || Ok(CpuBackend::new()));
    let configure = |player: &mut Player<_, _>, clip: &ClipSettings| {
        player
            .configure(PlayerSettings {
                analysis: &analysis,
                clip,
                output: small_output(),
                full_quality: false,
            })
            .unwrap()
    };
    assert!(configure(&mut player, &settings).rebuilt);
    let at = Rational::integer(2);
    let still = block_on(player.still(at)).unwrap();
    let (before, after) = (still.before.unwrap(), still.after.unwrap());
    assert_eq!((before.time, after.time), (at, at));

    let resized = player.configure(PlayerSettings {
        analysis: &analysis,
        clip: &settings,
        output: OutputSettings {
            size: SizeSetting::Hd720,
            ..small_output()
        },
        full_quality: false,
    });
    assert!(resized.unwrap().rebuilt);
    assert!(configure(&mut player, &settings).rebuilt);
    let still = block_on(player.still(at)).unwrap();
    assert_eq!(still.after.as_ref(), Some(&after));

    settings.brightness = 20.0;
    assert!(!configure(&mut player, &settings).rebuilt);
    let refreshed = block_on(player.refresh(at)).unwrap();
    assert!(refreshed.before.is_none());
    assert_ne!(refreshed.after.unwrap().luma, after.luma);
    let again = block_on(player.still(at)).unwrap();
    assert_eq!(again.before.unwrap(), before);

    player.start(at).unwrap();
    let (mut shown, mut sound) = (Vec::new(), Vec::new());
    loop {
        let step = block_on(player.step()).unwrap();
        shown.extend(step.after.iter().map(|frame| frame.time));
        if let Some(frame) = &step.before {
            let until = frame.time + Rational::integer(1);
            while let Some(packet) = player.next_audio(until).unwrap() {
                sound.push(packet.time);
            }
        }
        if step.ended {
            break;
        }
    }
    assert_eq!(shown.first(), Some(&at));
    assert_eq!(shown.len(), 50);
    assert!(sound.first().is_some_and(|&time| time >= at));
    assert!(sound.len() > 20);
}

#[test]
fn stabilisation_waits_for_motion_measured_for_the_same_picture() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "tape", 1)]).unwrap();
    let analysis = analysis_of(&recording);
    let settings = ClipSettings {
        stabilisation: Some(100.0),
        ..ClipSettings::default()
    };
    let mut player = Player::new(recording.clone(), || Ok(CpuBackend::new()));
    let found = player
        .configure(PlayerSettings {
            analysis: &analysis,
            clip: &settings,
            output: small_output(),
            full_quality: false,
        })
        .unwrap();
    assert!(found.needs_motion);
    let info = settings.applied(&analysis.info);
    let measured = block_on(analyse_motion(&recording, &info, &Control::new())).unwrap();
    let stored = StoredMotion::new(&info, measured);
    let bytes = stored.encode();
    let restored = StoredMotion::decode(&bytes).unwrap();
    assert_eq!(restored, stored);
    assert_eq!(restored.analysis.plan(100.0), stored.analysis.plan(100.0));
    assert!(StoredMotion::decode(&bytes[..bytes.len() - 1]).is_none());
    assert!(player.set_motion(Arc::new(restored)));
    let small = thumbnail(&recording, 192).unwrap();
    let height = match recording.info().shape {
        DisplayShape::FourByThree => 144,
        DisplayShape::SixteenByNine => 108,
    };
    assert_eq!((small.width, small.height), (192, height));
    assert_eq!(small.rgba.len(), 192 * height * 4);
}

#[test]
fn a_failed_render_rebuilds_the_engines_on_the_next_configure() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "tape", 1)]).unwrap();
    let mut analysis = analysis_of(&recording);
    analysis.info.raster = Raster::new(352, 288);
    let settings = ClipSettings::default();
    let settings = PlayerSettings {
        analysis: &analysis,
        clip: &settings,
        output: small_output(),
        full_quality: false,
    };
    let backends = Cell::new(0);
    let mut player = Player::new(recording.clone(), || {
        backends.set(backends.get() + 1);
        Ok(CpuBackend::new())
    });
    assert!(player.configure(settings).unwrap().rebuilt);
    assert!(!player.configure(settings).unwrap().rebuilt);
    assert!(block_on(player.still(Rational::ZERO)).is_err());
    let first = backends.get();
    assert!(block_on(player.still(Rational::ZERO)).is_err());
    assert!(backends.get() > first);
    assert!(player.configure(settings).unwrap().rebuilt);
}
