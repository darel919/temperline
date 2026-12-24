// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{DisplayShape, Raster, Rational};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sequence {
    pub width: usize,
    pub height: usize,
    pub aspect_code: u8,
    pub rate_code: u8,
    pub progressive: bool,
    pub chroma_format: u8,
    pub rate_extension: (i64, i64),
}

impl Sequence {
    pub(crate) fn parse(body: &[u8]) -> Self {
        let (first, second, third, fourth) =
            (byte(body, 0), byte(body, 1), byte(body, 2), byte(body, 3));
        Self {
            width: usize::from(first) << 4 | usize::from(second >> 4),
            height: usize::from(second & 0x0F) << 8 | usize::from(third),
            aspect_code: fourth >> 4,
            rate_code: fourth & 0x0F,
            chroma_format: 1,
            ..Self::default()
        }
    }

    pub(crate) fn extend(&mut self, body: &[u8]) {
        let (flags, sizes, rates) = (byte(body, 1), byte(body, 2), byte(body, 5));
        self.progressive = flags & 0x08 != 0;
        self.chroma_format = flags >> 1 & 3;
        self.width |= (usize::from(flags & 1) << 1 | usize::from(sizes >> 7)) << 12;
        self.height |= usize::from(sizes >> 5 & 3) << 12;
        self.rate_extension = (i64::from(rates >> 5 & 3), i64::from(rates & 0x1F));
    }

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
        let &(numerator, denominator) = TABLE.get(usize::from(self.rate_code).checked_sub(1)?)?;
        let (extra_numerator, extra_denominator) = self.rate_extension;
        Some(
            Rational::new(numerator, denominator)
                * Rational::new(extra_numerator + 1, extra_denominator + 1),
        )
    }

    pub(crate) fn shape(&self) -> DisplayShape {
        if self.aspect_code == 3 {
            DisplayShape::SixteenByNine
        } else {
            DisplayShape::FourByThree
        }
    }

    pub(crate) fn raster(&self) -> Raster {
        Raster::new(self.width, self.height)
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

#[derive(Debug, Clone, Copy)]
pub(crate) struct Picture {
    pub coding: CodingType,
    pub structure: Structure,
    pub top_field_first: bool,
    pub repeat_first_field: bool,
    pub progressive_frame: bool,
    pub extended: bool,
    pub sliced: bool,
    pub pts: Option<i64>,
}

impl Picture {
    pub(crate) fn parse(body: &[u8], pts: Option<i64>) -> Option<Self> {
        let coding = match byte(body, 1) >> 3 & 7 {
            1 => CodingType::Intra,
            2 => CodingType::Predicted,
            3 => CodingType::Bidirectional,
            _ => return None,
        };
        Some(Self {
            coding,
            structure: Structure::Frame,
            top_field_first: false,
            repeat_first_field: false,
            progressive_frame: true,
            extended: false,
            sliced: false,
            pts,
        })
    }

    pub(crate) fn extend(&mut self, body: &[u8]) {
        self.structure = match byte(body, 2) & 3 {
            1 => Structure::TopField,
            2 => Structure::BottomField,
            _ => Structure::Frame,
        };
        self.top_field_first = byte(body, 3) & 0x80 != 0;
        self.repeat_first_field = byte(body, 3) & 0x02 != 0;
        self.progressive_frame = byte(body, 4) & 0x80 != 0;
        self.extended = true;
    }
}

pub(crate) fn byte(body: &[u8], index: usize) -> u8 {
    body.get(index).copied().unwrap_or(0)
}
