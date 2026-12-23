// SPDX-License-Identifier: AGPL-3.0-only

mod coefficient_codes;

use std::sync::LazyLock;

use super::vlc::VlcTable;

pub(crate) const END_OF_BLOCK: u32 = 0xFFFF;
pub(crate) const ESCAPE: u32 = 0xFFFE;

pub(crate) static ZERO: LazyLock<VlcTable> =
    LazyLock::new(|| VlcTable::new(&coefficient_codes::ZERO));
pub(crate) static ONE: LazyLock<VlcTable> =
    LazyLock::new(|| VlcTable::new(&coefficient_codes::ONE));
