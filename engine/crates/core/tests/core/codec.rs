// SPDX-License-Identifier: AGPL-3.0-only

use temperline_core::{ClipSettings, Control, Conversion, block_on, convert};
use temperline_gpu::CpuBackend;
use temperline_model::{
    EncodeConfig, EncodeError, EncodedSample, Encoder, EncoderInfo, OutputFrame, VideoCodec,
};

use crate::support::{FakeEncoder, Scratch, analysis_of, clip, recording, small_output};

#[derive(Default)]
struct FallingBack(FakeEncoder);

impl Encoder for FallingBack {
    fn configure(&mut self, config: &EncodeConfig) -> Result<EncoderInfo, EncodeError> {
        let info = self.0.configure(config)?;
        Ok(EncoderInfo {
            codec: VideoCodec::H264,
            ten_bit: false,
            ..info
        })
    }

    fn encode(&mut self, frame: &OutputFrame) -> Result<Vec<EncodedSample>, EncodeError> {
        self.0.encode(frame)
    }

    fn finish(&mut self) -> Result<Vec<EncodedSample>, EncodeError> {
        self.0.finish()
    }

    fn codec_configuration(&self) -> Option<Vec<u8>> {
        self.0.codec_configuration()
    }
}

#[test]
fn the_movie_is_labelled_with_the_codec_the_encoder_used() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "fallback", 1)]).unwrap();
    let analysis = analysis_of(&recording);
    let mut output = small_output();
    output.codec = VideoCodec::Hevc;
    let request = Conversion {
        recording: &recording,
        analysis: &analysis,
        clip: &ClipSettings::default(),
        output,
        recorded_at_unix_seconds: None,
        sample_seconds: None,
    };
    let (_, movie) = block_on(convert(
        request,
        CpuBackend::new(),
        FallingBack::default(),
        Vec::new(),
        &Control::new(),
        |_| {},
    ))
    .unwrap();
    let has = |tag: &[u8]| movie.windows(tag.len()).any(|window| window == tag);
    assert!(has(b"avc1") && !has(b"hvc1"));
}
