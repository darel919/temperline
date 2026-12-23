// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{MediaError, VideoFrame};

use super::bits::BitReader;
use super::headers::{
    self, CodingType, PictureHeader, QuantiserMatrices, SequenceHeader, Structure,
};
use super::picture::SliceData;
use super::pool::Pool;
use super::slice::Scratch;

const MAXIMUM_SLICE_BYTES: usize = 1 << 24;
const MAXIMUM_SLICES: usize = 1 << 14;

pub(crate) struct DecodedFrame {
    pub(crate) frame: VideoFrame,
    pub(crate) pts: Option<i64>,
}

#[derive(Default)]
pub(crate) struct VideoDecoder {
    pub(crate) sequence: SequenceHeader,
    has_sequence: bool,
    matrices: QuantiserMatrices,
    picture: Option<PictureHeader>,
    picture_timestamp: Option<i64>,
    has_coding_extension: bool,
    slices: Vec<SliceData>,
    slice_data: Vec<u8>,
    decoded: Vec<bool>,
    scratch: Box<Scratch>,
    first_field_parity: Option<usize>,
    closed_group: bool,
    pool: Pool,
}

impl VideoDecoder {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn restart(&mut self) {
        self.sequence = SequenceHeader::default();
        self.has_sequence = false;
        self.matrices = QuantiserMatrices::default();
        self.picture_timestamp = None;
        self.first_field_parity = None;
        self.closed_group = false;
        self.pool.reset();
        self.clear_picture();
    }

    pub(crate) fn consume(
        &mut self,
        code: u8,
        body: &[u8],
        pts: Option<i64>,
    ) -> Result<(), MediaError> {
        match code {
            0x00 => {
                self.finish_picture()?;
                self.picture = headers::picture(body);
                self.picture_timestamp = pts;
            }
            0x01..=0xAF => self.collect_slice(usize::from(code) - 1, body),
            0xB3 => {
                self.finish_picture()?;
                self.read_sequence(body)?;
            }
            0xB5 => self.read_extension(body)?,
            0xB8 => {
                self.finish_picture()?;
                self.closed_group = body.get(3).is_some_and(|flags| flags & 0x40 != 0);
            }
            0xB7 => self.finish_picture()?,
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn flush(&mut self) -> Result<(), MediaError> {
        self.finish_picture()?;
        self.pool.release_backward();
        Ok(())
    }

    pub(crate) fn take_frame(&mut self) -> Option<DecodedFrame> {
        let (width, height) = (self.sequence.width, self.sequence.height);
        let buffer = self.pool.take_ready()?;
        Some(DecodedFrame {
            frame: buffer.frame(width, height),
            pts: buffer.pts,
        })
    }

    fn collect_slice(&mut self, row: usize, body: &[u8]) {
        let start = self.slice_data.len();
        if self.picture.is_none()
            || start + body.len() > MAXIMUM_SLICE_BYTES
            || self.slices.len() >= MAXIMUM_SLICES
        {
            return;
        }
        self.slice_data.extend_from_slice(body);
        self.slices.push(SliceData {
            row,
            bytes: start..self.slice_data.len(),
        });
    }

    fn read_sequence(&mut self, body: &[u8]) -> Result<(), MediaError> {
        let header = headers::sequence(body, &mut self.matrices);
        if self.has_sequence
            && (header.width != self.sequence.width || header.height != self.sequence.height)
        {
            return Err(MediaError::Unreadable);
        }
        if !header.raster().is_supported() {
            return Err(MediaError::NotStandardDefinition);
        }
        let is_progressive = self.sequence.is_progressive;
        self.sequence = SequenceHeader {
            is_progressive,
            ..header
        };
        self.has_sequence = true;
        Ok(())
    }

    fn read_extension(&mut self, body: &[u8]) -> Result<(), MediaError> {
        let mut reader = BitReader::new(body);
        match reader.read(4) {
            1 => self.read_sequence_extension(&mut reader)?,
            3 => headers::matrix_extension(&mut reader, &mut self.matrices),
            8 => {
                if let Some(header) = self.picture.as_mut() {
                    headers::picture_extension(&mut reader, header);
                    self.has_coding_extension = true;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn read_sequence_extension(&mut self, reader: &mut BitReader) -> Result<(), MediaError> {
        let mut extended = self.sequence.clone();
        headers::sequence_extension(reader, &mut extended);
        if extended.raster() != self.sequence.raster() {
            return Err(MediaError::Unreadable);
        }
        self.sequence = extended;
        Ok(())
    }

    fn clear_picture(&mut self) {
        self.picture = None;
        self.has_coding_extension = false;
        self.slices.clear();
        self.slice_data.clear();
    }

    pub(crate) fn finish_picture(&mut self) -> Result<(), MediaError> {
        let result = self.decode_picture();
        self.clear_picture();
        result
    }

    fn decode_picture(&mut self) -> Result<(), MediaError> {
        let Some(header) = self.picture else {
            return Ok(());
        };
        if !self.has_sequence || self.slices.is_empty() {
            return Ok(());
        }
        if !self.has_coding_extension || self.sequence.chroma_format != 1 {
            return Err(MediaError::Unreadable);
        }
        if !self.sequence.raster().is_supported() {
            return Err(MediaError::NotStandardDefinition);
        }
        let parity = header.structure.parity();
        let is_second_field = header.structure != Structure::Frame
            && self.first_field_parity == Some(1 - parity)
            && self.pool.has_current();
        if !is_second_field && !self.begin(&header) {
            return Ok(());
        }
        self.decode_into(header, is_second_field);
        if header.structure == Structure::Frame || is_second_field {
            self.first_field_parity = None;
            self.pool
                .complete(header.coding_type == CodingType::Bidirectional);
        } else {
            self.first_field_parity = Some(parity);
        }
        Ok(())
    }

    fn macroblock_height(&self) -> usize {
        let height = self.sequence.height;
        if self.sequence.is_progressive {
            height.div_ceil(16)
        } else {
            height.div_ceil(32) * 2
        }
    }

    fn begin(&mut self, header: &PictureHeader) -> bool {
        let (width, height) = (
            self.sequence.width.div_ceil(16) * 16,
            self.macroblock_height() * 16,
        );
        let began = match header.coding_type {
            CodingType::Bidirectional => self.pool.begin_bidirectional(self.closed_group),
            coding_type => self.pool.begin_anchor(coding_type == CodingType::Intra),
        };
        if let Some(buffer) = began.then(|| self.pool.current_mut()).flatten() {
            buffer.reshape(width, height);
            buffer.describe(header, self.picture_timestamp);
        }
        began
    }

    fn decode_into(&mut self, header: PictureHeader, is_second_field: bool) {
        let macroblock_width = self.sequence.width.div_ceil(16);
        let macroblock_height = self.macroblock_height();
        self.decoded.clear();
        self.decoded
            .resize(macroblock_width * macroblock_height, false);
        let job = super::pool::Job {
            header,
            matrices: &self.matrices,
            is_second_field,
            macroblock_width,
            macroblock_height,
            slices: &self.slices,
            data: &self.slice_data,
        };
        self.pool.decode(job, &mut self.scratch, &mut self.decoded);
    }
}
