// SPDX-License-Identifier: AGPL-3.0-only

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use temperline_analysis::SizeSetting;
use temperline_core::{
    ClipAnalysis, ClipSettings, Control, Conversion, ConversionResult, CoreError, OutputSettings,
    Recording, analyse, block_on, convert, no_hints,
};
use temperline_gpu::{CpuBackend, DetailLevel};
use temperline_model::{
    ByteSource, EncodeConfig, EncodeError, EncodedSample, Encoder, EncoderInfo, OutputFrame,
    Rational, VideoCodec,
};

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("temperline-core-{}-{number}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

pub fn ffmpeg(arguments: &[&str]) {
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-nostdin"])
        .args(arguments)
        .status()
        .unwrap();
    assert!(status.success());
}

pub fn clip(directory: &Path, name: &str, seconds: u32) -> PathBuf {
    let path = directory.join(format!("{name}.mpg"));
    let video = format!("testsrc2=size=720x576:rate=50:duration={seconds}");
    let audio = format!("sine=frequency=440:sample_rate=48000:duration={seconds}");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        &video,
        "-f",
        "lavfi",
        "-i",
        &audio,
        "-ac",
        "2",
        "-vf",
        "tinterlace=interleave_top,fieldorder=tff",
        "-pix_fmt",
        "yuv420p",
        "-target",
        "pal-dvd",
        "-aspect",
        "16:9",
        "-flags",
        "+ilme+ildct",
        path.to_str().unwrap(),
    ]);
    path
}

pub fn audio_packets(path: &Path, directory: &Path) -> Vec<u8> {
    let target = directory.join(format!(
        "{}.ac3",
        path.file_name().unwrap().to_string_lossy()
    ));
    ffmpeg(&[
        "-i",
        path.to_str().unwrap(),
        "-map",
        "0:a",
        "-c",
        "copy",
        "-f",
        "ac3",
        target.to_str().unwrap(),
    ]);
    std::fs::read(target).unwrap()
}

pub fn recording(paths: &[PathBuf]) -> Result<Recording, CoreError> {
    let sources = paths
        .iter()
        .map(|path| Arc::new(std::fs::read(path).unwrap()) as Arc<dyn ByteSource>);
    Recording::open(sources.collect())
}

#[derive(Default)]
pub struct FakeEncoder {
    duration: Option<Rational>,
}

impl Encoder for FakeEncoder {
    fn configure(&mut self, config: &EncodeConfig) -> Result<EncoderInfo, EncodeError> {
        self.duration = Some(Rational::new(
            config.frame_rate.denominator(),
            config.frame_rate.numerator(),
        ));
        Ok(EncoderInfo {
            hardware: false,
            codec: config.codec,
            ten_bit: config.ten_bit,
        })
    }

    fn encode(&mut self, frame: &OutputFrame) -> Result<Vec<EncodedSample>, EncodeError> {
        let duration = self
            .duration
            .ok_or_else(|| EncodeError("not configured".into()))?;
        Ok(vec![EncodedSample {
            data: vec![0; 16],
            presentation: frame.time,
            decode: frame.time,
            duration,
            keyframe: true,
        }])
    }

    fn finish(&mut self) -> Result<Vec<EncodedSample>, EncodeError> {
        Ok(Vec::new())
    }

    fn codec_configuration(&self) -> Option<Vec<u8>> {
        Some(vec![1; 8])
    }
}

pub fn small_output() -> OutputSettings {
    OutputSettings {
        codec: VideoCodec::H264,
        size: SizeSetting::Original,
        detail: DetailLevel::Off,
    }
}

pub fn analysis_of(recording: &Recording) -> ClipAnalysis {
    block_on(analyse(recording, &mut no_hints, &Control::new())).unwrap()
}

pub fn convert_fake(
    recording: &Recording,
    clip: &ClipSettings,
    sample_seconds: Option<u32>,
    control: &Control,
    mut on_frame: impl FnMut(u64),
) -> Result<(ConversionResult, Vec<u8>), CoreError> {
    let analysis = analysis_of(recording);
    let request = Conversion {
        recording,
        analysis: &analysis,
        clip,
        output: small_output(),
        recorded_at_unix_seconds: Some(1_344_000_000),
        sample_seconds,
    };
    let backend = CpuBackend::new();
    let encoder = FakeEncoder::default();
    block_on(convert(
        request,
        backend,
        encoder,
        Vec::new(),
        control,
        |progress| on_frame(progress.frames_done),
    ))
}
