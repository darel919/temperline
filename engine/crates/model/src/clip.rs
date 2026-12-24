// SPDX-License-Identifier: AGPL-3.0-only

use crate::Rational;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Raster {
    pub width: usize,
    pub height: usize,
}

impl Raster {
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    pub fn is_supported(self) -> bool {
        matches!(self.width, 720 | 704 | 352) && matches!(self.height, 576 | 480)
    }

    pub fn is_pal(self) -> bool {
        self.height == 576
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayShape {
    FourByThree,
    SixteenByNine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScanType {
    TopFirst,
    BottomFirst,
    Progressive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScanSource {
    Stream,
    Content,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCodec {
    Ac3,
    MpegLayer2,
    Lpcm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioInfo {
    pub codec: AudioCodec,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPacket {
    pub data: Vec<u8>,
    pub time: Rational,
    pub duration: Rational,
    pub info: AudioInfo,
}

impl AudioPacket {
    pub fn end(&self) -> Rational {
        self.time + self.duration
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipInfo {
    pub raster: Raster,
    pub frame_rate: Rational,
    pub shape: DisplayShape,
    pub scan: ScanType,
    pub scan_source: ScanSource,
    pub duration: Rational,
    pub audio: Option<AudioInfo>,
    pub uses_repeat_first_field: bool,
}
