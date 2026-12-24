// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_core::{
    ClipSettings, Control, Conversion, OutputSettings, Recording, block_on, convert,
};
use temperline_encode::VideoToolboxEncoder;
use temperline_gpu::CpuBackend;

use crate::disk::DiskFile;
use crate::support::{Scratch, analysis_of, audio_packets, clip, ffmpeg};

#[test]
fn converts_to_a_playable_movie_with_identical_audio() {
    let scratch = Scratch::new();
    let source = clip(&scratch.0, "tape", 1);
    let before = std::fs::read(&source).unwrap();
    let input = DiskFile::open(&source).unwrap();
    let recording = Recording::open(vec![Arc::new(input)]).unwrap();
    let analysis = analysis_of(&recording);
    let settings = ClipSettings::default();
    let request = Conversion {
        recording: &recording,
        analysis: &analysis,
        clip: &settings,
        output: OutputSettings::default(),
        recorded_at_unix_seconds: Some(1_344_000_000),
        sample_seconds: None,
    };
    let output = scratch.0.join("tape.mp4");
    let sink = DiskFile::create(&output).unwrap();
    let encoder = VideoToolboxEncoder::new();
    let (result, _) = block_on(convert(
        request,
        CpuBackend::new(),
        encoder,
        sink,
        &Control::new(),
        |_| {},
    ))
    .unwrap();
    assert_eq!(result.frames, 50);
    assert_eq!(
        audio_packets(&output, &scratch.0),
        audio_packets(&source, &scratch.0)
    );
    assert_eq!(std::fs::read(&source).unwrap(), before);
    ffmpeg(&[
        "-xerror",
        "-i",
        output.to_str().unwrap(),
        "-map",
        "0:v",
        "-f",
        "null",
        "-",
    ]);
}
