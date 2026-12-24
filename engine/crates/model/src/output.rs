// SPDX-License-Identifier: AGPL-3.0-only

use crate::{Raster, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFrame {
    pub size: Raster,
    pub ten_bit: bool,
    pub luma: Vec<u8>,
    pub chroma: Vec<u8>,
    pub time: Rational,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    Hevc,
    H264,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EncodeConfig {
    pub size: Raster,
    pub codec: VideoCodec,
    pub ten_bit: bool,
    pub frame_rate: Rational,
    pub pal: bool,
    pub quality: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderInfo {
    pub hardware: bool,
    pub codec: VideoCodec,
    pub ten_bit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedSample {
    pub data: Vec<u8>,
    pub presentation: Rational,
    pub decode: Rational,
    pub duration: Rational,
    pub keyframe: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeError(pub String);

impl std::fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "encoder failed: {}", self.0)
    }
}

impl std::error::Error for EncodeError {}

pub trait Encoder {
    fn configure(&mut self, config: &EncodeConfig) -> Result<EncoderInfo, EncodeError>;
    fn encode(&mut self, frame: &OutputFrame) -> Result<Vec<EncodedSample>, EncodeError>;
    fn finish(&mut self) -> Result<Vec<EncodedSample>, EncodeError>;
    fn codec_configuration(&self) -> Option<Vec<u8>>;
}
