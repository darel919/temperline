// SPDX-License-Identifier: AGPL-3.0-only

use crate::decider::GREEN_AXIS;
use crate::values::ColourValues;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Blacks,
    Highlights,
    Shadows,
    Contrast,
    Colour,
    Warmth,
    GreenTint,
    MagentaTint,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColourChange {
    pub kind: ChangeKind,
    pub percent: f64,
}

impl ColourValues {
    pub fn changes(&self, amount: f64) -> Vec<ColourChange> {
        let applied = self.scaled((amount / 100.0).clamp(0.0, 1.5) as f32);
        let slider: f32 = 0.02;
        let green = applied.mid_tint.dot(GREEN_AXIS) / (slider * 2f32.sqrt());
        let shares = [
            (ChangeKind::Blacks, applied.black / 255.0),
            (ChangeKind::Highlights, applied.white / 255.0),
            (ChangeKind::Shadows, 1.0 - applied.gamma),
            (ChangeKind::Contrast, applied.contrast - 1.0),
            (ChangeKind::Colour, applied.colour - 1.0),
            (
                ChangeKind::Warmth,
                (applied.mid_tint.x - applied.mid_tint.y) / 2.0 / slider,
            ),
            (ChangeKind::GreenTint, -green.max(0.0)),
            (ChangeKind::MagentaTint, green.min(0.0)),
        ];
        shares
            .into_iter()
            .filter_map(|(kind, share)| {
                let percent = (f64::from(share) * 100.0).round();
                (percent != 0.0).then_some(ColourChange { kind, percent })
            })
            .collect()
    }
}
