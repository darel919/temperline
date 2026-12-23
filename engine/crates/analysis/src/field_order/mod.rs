// SPDX-License-Identifier: AGPL-3.0-only

mod detector;
mod metrics;

pub use detector::{adjacent_pairs, detect_field_order};

use temperline_model::{ScanSource, ScanType};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldOrderResult {
    pub scan: ScanType,
    pub source: ScanSource,
    pub confidence: f64,
}
