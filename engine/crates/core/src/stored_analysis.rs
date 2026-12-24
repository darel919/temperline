// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::{ColourPlan, ColourValues, PlannedShot, ShotCorrection, ShotReason, Vec2};
use temperline_model::{
    AudioCodec, AudioInfo, ClipInfo, DisplayShape, Raster, Rational, ScanSource, ScanType,
};

use crate::ClipAnalysis;
use crate::bytes::{Reader, put_time};

const MAGIC: &[u8; 4] = b"TLA1";
const SHAPES: [DisplayShape; 2] = [DisplayShape::FourByThree, DisplayShape::SixteenByNine];
const SCANS: [ScanType; 3] = [
    ScanType::TopFirst,
    ScanType::BottomFirst,
    ScanType::Progressive,
];
const SCAN_SOURCES: [ScanSource; 3] = [ScanSource::Stream, ScanSource::Content, ScanSource::User];
const AUDIO_CODECS: [AudioCodec; 3] = [AudioCodec::Ac3, AudioCodec::MpegLayer2, AudioCodec::Lpcm];

impl ClipAnalysis {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        put_info(&mut bytes, &self.info);
        bytes.extend(self.field_order_confidence.to_le_bytes());
        bytes.extend((self.colour.shots().len() as u32).to_le_bytes());
        for shot in self.colour.shots() {
            put_shot(&mut bytes, shot);
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        if reader.take(MAGIC.len())? != MAGIC {
            return None;
        }
        let info = info(&mut reader)?;
        let field_order_confidence = double(&mut reader)?;
        let count = u32::from_le_bytes(reader.array()?);
        let mut shots = Vec::new();
        for _ in 0..count {
            shots.push(shot(&mut reader)?);
        }
        reader.0.is_empty().then(|| Self {
            info,
            colour: ColourPlan::new(shots),
            field_order_confidence,
        })
    }
}

fn index_of<T: PartialEq>(table: &[T], value: &T) -> u8 {
    table.iter().position(|item| item == value).unwrap_or(0) as u8
}

fn pick<T: Copy>(table: &[T], reader: &mut Reader<'_>) -> Option<T> {
    let [index] = reader.array()?;
    table.get(usize::from(index)).copied()
}

fn flag(reader: &mut Reader<'_>) -> Option<bool> {
    pick(&[false, true], reader)
}

fn double(reader: &mut Reader<'_>) -> Option<f64> {
    Some(f64::from_le_bytes(reader.array()?)).filter(|value| value.is_finite())
}

fn single(reader: &mut Reader<'_>) -> Option<f32> {
    Some(f32::from_le_bytes(reader.array()?)).filter(|value| value.is_finite())
}

fn put_info(bytes: &mut Vec<u8>, info: &ClipInfo) {
    bytes.extend((info.raster.width as u32).to_le_bytes());
    bytes.extend((info.raster.height as u32).to_le_bytes());
    put_time(bytes, info.frame_rate);
    bytes.push(index_of(&SHAPES, &info.shape));
    bytes.push(index_of(&SCANS, &info.scan));
    bytes.push(index_of(&SCAN_SOURCES, &info.scan_source));
    put_time(bytes, info.duration);
    bytes.push(u8::from(info.audio.is_some()));
    if let Some(audio) = info.audio {
        bytes.push(index_of(&AUDIO_CODECS, &audio.codec));
        bytes.extend(audio.sample_rate.to_le_bytes());
        bytes.extend(audio.channels.to_le_bytes());
        bytes.extend(audio.bits_per_sample.to_le_bytes());
    }
    bytes.push(u8::from(info.uses_repeat_first_field));
}

fn info(reader: &mut Reader<'_>) -> Option<ClipInfo> {
    let width = u32::from_le_bytes(reader.array()?) as usize;
    let height = u32::from_le_bytes(reader.array()?) as usize;
    let raster = Some(Raster::new(width, height)).filter(|raster| raster.is_supported())?;
    let frame_rate = reader.time().filter(|&rate| rate > Rational::ZERO)?;
    let shape = pick(&SHAPES, reader)?;
    let scan = pick(&SCANS, reader)?;
    let scan_source = pick(&SCAN_SOURCES, reader)?;
    let duration = reader.time().filter(|&time| time >= Rational::ZERO)?;
    let audio = if flag(reader)? {
        Some(AudioInfo {
            codec: pick(&AUDIO_CODECS, reader)?,
            sample_rate: u32::from_le_bytes(reader.array()?),
            channels: u16::from_le_bytes(reader.array()?),
            bits_per_sample: u16::from_le_bytes(reader.array()?),
        })
    } else {
        None
    };
    Some(ClipInfo {
        raster,
        frame_rate,
        shape,
        scan,
        scan_source,
        duration,
        audio,
        uses_repeat_first_field: flag(reader)?,
    })
}

fn put_shot(bytes: &mut Vec<u8>, shot: &PlannedShot) {
    bytes.extend(shot.start.to_le_bytes());
    bytes.extend(shot.duration.to_le_bytes());
    bytes.push(u8::from(shot.continuous));
    bytes.extend(shot.correction.confidence.to_le_bytes());
    bytes.extend(shot.correction.reason.bits().to_le_bytes());
    bytes.extend((shot.correction.steps().len() as u32).to_le_bytes());
    for step in shot.correction.steps() {
        for value in [
            step.black,
            step.white,
            step.gamma,
            step.contrast,
            step.colour,
        ] {
            bytes.extend(value.to_le_bytes());
        }
        for tint in [step.shadow_tint, step.mid_tint, step.highlight_tint] {
            bytes.extend(tint.x.to_le_bytes());
            bytes.extend(tint.y.to_le_bytes());
        }
    }
}

fn shot(reader: &mut Reader<'_>) -> Option<PlannedShot> {
    let start = double(reader)?;
    let duration = double(reader)?;
    let continuous = flag(reader)?;
    let confidence = single(reader)?;
    let reason = ShotReason::from_bits(u32::from_le_bytes(reader.array()?));
    let count = u32::from_le_bytes(reader.array()?);
    let mut steps = Vec::new();
    for _ in 0..count {
        steps.push(values(reader)?);
    }
    Some(PlannedShot {
        start,
        duration,
        correction: ShotCorrection::new(steps, confidence, reason),
        continuous,
    })
}

fn values(reader: &mut Reader<'_>) -> Option<ColourValues> {
    let tint = |reader: &mut Reader<'_>| Some(Vec2::new(single(reader)?, single(reader)?));
    Some(ColourValues {
        black: single(reader)?,
        white: single(reader)?,
        gamma: single(reader)?,
        contrast: single(reader)?,
        colour: single(reader)?,
        shadow_tint: tint(reader)?,
        mid_tint: tint(reader)?,
        highlight_tint: tint(reader)?,
    })
}
