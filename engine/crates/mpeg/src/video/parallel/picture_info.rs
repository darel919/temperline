// SPDX-License-Identifier: AGPL-3.0-only

use super::message::Batch;
use crate::video::bits::BitReader;
use crate::video::headers::{self, CodingType};

pub(super) struct PictureInfo {
    pub(super) coding_type: CodingType,
    field_parity: Option<usize>,
}

pub(super) fn inspect(batch: &Batch) -> Option<PictureInfo> {
    let mut units = batch.units();
    let first = units.next().filter(|unit| unit.code == 0)?;
    let mut header = headers::picture(first.body)?;
    let (mut has_extension, mut has_slices) = (false, false);
    for unit in units {
        if unit.code == 0xB5 {
            let mut reader = BitReader::new(unit.body);
            if reader.read(4) == 8 {
                headers::picture_extension(&mut reader, &mut header);
                has_extension = true;
            }
        }
        has_slices |= (0x01..=0xAF).contains(&unit.code);
    }
    (has_extension && has_slices).then(|| PictureInfo {
        coding_type: header.coding_type,
        field_parity: header
            .structure
            .is_field()
            .then(|| header.structure.parity()),
    })
}

#[derive(Default)]
pub(super) struct FieldPairing {
    first: Option<usize>,
}

impl FieldPairing {
    pub(super) fn completes_frame(&mut self, picture: &PictureInfo) -> bool {
        let is_second = picture
            .field_parity
            .is_some_and(|parity| self.first == Some(1 - parity));
        self.first = if is_second {
            None
        } else {
            picture.field_parity
        };
        is_second
    }
}
