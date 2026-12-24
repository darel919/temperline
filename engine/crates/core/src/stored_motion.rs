// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::SizeSetting;
use temperline_analysis::output_size;
use temperline_analysis::stabilisation::{CameraPath, MotionAnalysis};
use temperline_model::{ClipInfo, DisplayShape, Raster, ScanType};

use crate::bytes::Reader;

const MAGIC: &[u8; 4] = b"TLM1";
const SHAPES: [DisplayShape; 2] = [DisplayShape::FourByThree, DisplayShape::SixteenByNine];
const SCANS: [ScanType; 3] = [
    ScanType::TopFirst,
    ScanType::BottomFirst,
    ScanType::Progressive,
];

#[derive(Debug, Clone, PartialEq)]
pub struct StoredMotion {
    pub raster: Raster,
    pub shape: DisplayShape,
    pub scan: ScanType,
    pub analysis: MotionAnalysis,
}

impl StoredMotion {
    pub fn new(info: &ClipInfo, analysis: MotionAnalysis) -> Self {
        Self {
            raster: info.raster,
            shape: info.shape,
            scan: info.scan,
            analysis,
        }
    }

    pub fn matches(&self, info: &ClipInfo) -> bool {
        (self.raster, self.shape, self.scan) == (info.raster, info.shape, info.scan)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend((self.raster.width as u32).to_le_bytes());
        bytes.extend((self.raster.height as u32).to_le_bytes());
        bytes.push(u8::from(self.shape == SHAPES[1]));
        bytes.push(
            SCANS
                .iter()
                .position(|&scan| scan == self.scan)
                .unwrap_or(0) as u8,
        );
        let path = &self.analysis.path;
        bytes.extend((path.times().len() as u32).to_le_bytes());
        for (index, time) in path.times().iter().enumerate() {
            bytes.extend(time.to_le_bytes());
            for values in [path.x(), path.y(), path.angle(), path.support()] {
                bytes.extend(values[index].to_le_bytes());
            }
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        if reader.take(MAGIC.len())? != MAGIC {
            return None;
        }
        let width = u32::from_le_bytes(reader.array()?) as usize;
        let height = u32::from_le_bytes(reader.array()?) as usize;
        let raster = Some(Raster::new(width, height)).filter(|raster| raster.is_supported())?;
        let [shape, scan] = reader.array()?;
        let shape = *SHAPES.get(usize::from(shape))?;
        let scan = *SCANS.get(usize::from(scan))?;
        let count = u32::from_le_bytes(reader.array()?);
        let mut samples = Vec::new();
        for _ in 0..count {
            samples.push(sample(&mut reader)?);
        }
        let square = output_size(raster, shape, SizeSetting::Original);
        let display_aspect = square.width as f32 / square.height as f32;
        let pixel_aspect = display_aspect * raster.height as f32 / raster.width as f32;
        reader.0.is_empty().then(|| Self {
            raster,
            shape,
            scan,
            analysis: MotionAnalysis {
                path: CameraPath::restored(pixel_aspect, &samples),
                display_aspect,
            },
        })
    }
}

fn sample(reader: &mut Reader<'_>) -> Option<(f64, [f32; 4])> {
    let time = f64::from_le_bytes(reader.array()?);
    let mut values = [0.0_f32; 4];
    for value in &mut values {
        *value = Some(f32::from_le_bytes(reader.array()?)).filter(|value| value.is_finite())?;
    }
    time.is_finite().then_some((time, values))
}
