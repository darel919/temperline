// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Raster, Rational};

use super::bits::BitReader;
use super::quant::{INTRA_DEFAULT, NON_INTRA_DEFAULT, ZIGZAG};

#[derive(Debug, Clone, Default)]
pub(crate) struct SequenceHeader {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) frame_rate_code: u32,
    pub(crate) is_progressive: bool,
    pub(crate) chroma_format: u32,
    pub(crate) rate_extension_numerator: u32,
    pub(crate) rate_extension_denominator: u32,
}

impl SequenceHeader {
    pub(crate) fn frame_rate(&self) -> Option<Rational> {
        const TABLE: [(i64, i64); 8] = [
            (24000, 1001),
            (24, 1),
            (25, 1),
            (30000, 1001),
            (30, 1),
            (50, 1),
            (60000, 1001),
            (60, 1),
        ];
        let index = usize::try_from(self.frame_rate_code).ok()?.checked_sub(1)?;
        let &(numerator, denominator) = TABLE.get(index)?;
        let extension = Rational::new(
            i64::from(self.rate_extension_numerator + 1),
            i64::from(self.rate_extension_denominator + 1),
        );
        Some(Rational::new(numerator, denominator) * extension)
    }

    pub(crate) fn raster(&self) -> Raster {
        Raster::new(self.width, self.height)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct QuantiserMatrices {
    pub(crate) intra: [i32; 64],
    pub(crate) non_intra: [i32; 64],
}

impl Default for QuantiserMatrices {
    fn default() -> Self {
        Self {
            intra: INTRA_DEFAULT,
            non_intra: NON_INTRA_DEFAULT,
        }
    }
}

fn read_matrix(reader: &mut BitReader, matrix: &mut [i32; 64]) {
    for position in ZIGZAG {
        matrix[usize::from(position)] = reader.read(8) as i32;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodingType {
    Intra,
    Predicted,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Structure {
    TopField,
    BottomField,
    Frame,
}

impl Structure {
    pub(crate) fn is_field(self) -> bool {
        self != Self::Frame
    }

    pub(crate) fn parity(self) -> usize {
        usize::from(self == Self::BottomField)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PictureHeader {
    pub(crate) coding_type: CodingType,
    pub(crate) f_code: [[u32; 2]; 2],
    pub(crate) intra_dc_precision: u32,
    pub(crate) structure: Structure,
    pub(crate) top_field_first: bool,
    pub(crate) frame_prediction_frame_dct: bool,
    pub(crate) concealment_motion_vectors: bool,
    pub(crate) non_linear_quantiser: bool,
    pub(crate) intra_vlc_format: bool,
    pub(crate) alternate_scan: bool,
    pub(crate) repeat_first_field: bool,
    pub(crate) progressive_frame: bool,
}

pub(crate) fn sequence(body: &[u8], matrices: &mut QuantiserMatrices) -> SequenceHeader {
    let mut reader = BitReader::new(body);
    let mut header = SequenceHeader {
        chroma_format: 1,
        ..SequenceHeader::default()
    };
    header.width = reader.read(12) as usize;
    header.height = reader.read(12) as usize;
    reader.read(4);
    header.frame_rate_code = reader.read(4);
    reader.read(18);
    reader.read(1);
    reader.read(10);
    reader.read(1);
    *matrices = QuantiserMatrices::default();
    matrix_extension(&mut reader, matrices);
    header
}

pub(crate) fn sequence_extension(reader: &mut BitReader, header: &mut SequenceHeader) {
    reader.read(8);
    header.is_progressive = reader.flag();
    header.chroma_format = reader.read(2);
    header.width |= (reader.read(2) as usize) << 12;
    header.height |= (reader.read(2) as usize) << 12;
    reader.read(12);
    reader.read(1);
    reader.read(8);
    reader.read(1);
    header.rate_extension_numerator = reader.read(2);
    header.rate_extension_denominator = reader.read(5);
}

pub(crate) fn matrix_extension(reader: &mut BitReader, matrices: &mut QuantiserMatrices) {
    if reader.flag() {
        read_matrix(reader, &mut matrices.intra);
    }
    if reader.flag() {
        read_matrix(reader, &mut matrices.non_intra);
    }
}

pub(crate) fn picture(body: &[u8]) -> Option<PictureHeader> {
    let mut reader = BitReader::new(body);
    reader.read(10);
    let coding_type = match reader.read(3) {
        1 => CodingType::Intra,
        2 => CodingType::Predicted,
        3 => CodingType::Bidirectional,
        _ => return None,
    };
    Some(PictureHeader {
        coding_type,
        f_code: [[15; 2]; 2],
        intra_dc_precision: 0,
        structure: Structure::Frame,
        top_field_first: false,
        frame_prediction_frame_dct: true,
        concealment_motion_vectors: false,
        non_linear_quantiser: false,
        intra_vlc_format: false,
        alternate_scan: false,
        repeat_first_field: false,
        progressive_frame: true,
    })
}

pub(crate) fn picture_extension(reader: &mut BitReader, header: &mut PictureHeader) {
    for code in header.f_code.as_flattened_mut() {
        *code = reader.read(4);
    }
    header.intra_dc_precision = reader.read(2);
    header.structure = match reader.read(2) {
        1 => Structure::TopField,
        2 => Structure::BottomField,
        _ => Structure::Frame,
    };
    header.top_field_first = reader.flag();
    header.frame_prediction_frame_dct = reader.flag();
    header.concealment_motion_vectors = reader.flag();
    header.non_linear_quantiser = reader.flag();
    header.intra_vlc_format = reader.flag();
    header.alternate_scan = reader.flag();
    header.repeat_first_field = reader.flag();
    reader.flag();
    header.progressive_frame = reader.flag();
}
