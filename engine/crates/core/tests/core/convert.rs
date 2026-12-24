// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::TrimRange;
use temperline_core::{ClipSettings, Control, PreviewRequest, block_on, render_preview};
use temperline_gpu::CpuBackend;
use temperline_model::{Raster, Rational, ScanType};

use crate::support::{
    Scratch, analysis_of, audio_packets, clip, convert_fake, recording, small_output,
};

fn run(
    paths: &[std::path::PathBuf],
    settings: ClipSettings,
    sample: Option<u32>,
) -> (u64, Vec<u8>) {
    let recording = recording(paths).unwrap();
    let (result, movie) =
        convert_fake(&recording, &settings, sample, &Control::new(), |_| {}).unwrap();
    assert_eq!(result.frames, result.expected_frames);
    assert_eq!(result.audio_channels, Some(2));
    (result.frames, movie)
}

#[test]
fn every_field_becomes_one_frame_and_audio_is_untouched() {
    let scratch = Scratch::new();
    let source = clip(&scratch.0, "tape", 1);
    let (frames, movie) = run(std::slice::from_ref(&source), ClipSettings::default(), None);
    assert_eq!(frames, 50);
    let output = scratch.0.join("tape.mp4");
    std::fs::write(&output, movie).unwrap();
    assert_eq!(
        audio_packets(&output, &scratch.0),
        audio_packets(&source, &scratch.0)
    );
}

#[test]
fn split_parts_become_one_continuous_movie() {
    let scratch = Scratch::new();
    let parts = [
        clip(&scratch.0, "M2U00001", 1),
        clip(&scratch.0, "M2U00002", 1),
    ];
    let (frames, _) = run(&parts, ClipSettings::default(), None);
    assert_eq!(frames, 100);
}

#[test]
fn trim_and_sample_length_limit_the_frames() {
    let scratch = Scratch::new();
    let source = [clip(&scratch.0, "trim", 3)];
    let settings = ClipSettings {
        trim: Some(TrimRange {
            start: Some(1.0),
            end: Some(2.0),
        }),
        ..Default::default()
    };
    let (trimmed, movie) = run(&source, settings, None);
    assert_eq!(trimmed, 50);
    let output = scratch.0.join("trim.mp4");
    std::fs::write(&output, movie).unwrap();
    let kept = audio_packets(&output, &scratch.0);
    assert!(!kept.is_empty());
    let original = audio_packets(&source[0], &scratch.0);
    assert!(original.windows(kept.len()).any(|window| window == kept));
    let (sampled, _) = run(&source, ClipSettings::default(), Some(1));
    assert_eq!(sampled, 50);
}

#[test]
fn stabilisation_keeps_every_frame() {
    let scratch = Scratch::new();
    let source = [clip(&scratch.0, "steady", 1)];
    let settings = ClipSettings {
        stabilisation: Some(60.0),
        ..Default::default()
    };
    assert_eq!(run(&source, settings, None).0, 50);
}

#[test]
fn preview_renders_both_sides_at_the_requested_time() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "preview", 2)]).unwrap();
    let analysis = analysis_of(&recording);
    assert_eq!(analysis.info.scan, ScanType::TopFirst);
    let clip = ClipSettings::default();
    for full_quality in [false, true] {
        let request = PreviewRequest {
            recording: &recording,
            analysis: &analysis,
            clip: &clip,
            output: small_output(),
            stabilisation: None,
            full_quality,
            time: Rational::integer(1),
        };
        let preview = block_on(render_preview(request, CpuBackend::new)).unwrap();
        assert_eq!(preview.after.size, Raster::new(1024, 576));
        assert_eq!(preview.before.size, preview.after.size);
        assert_eq!(preview.after.time, Rational::integer(1));
    }
}
