// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManualAdjustment {
    pub auto_colour: bool,
    pub amount: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub warmth: f32,
    pub colour: f32,
}

impl ManualAdjustment {
    pub const fn new(auto_colour: bool) -> Self {
        Self {
            auto_colour,
            amount: 1.0,
            brightness: 0.0,
            contrast: 0.0,
            warmth: 0.0,
            colour: 0.0,
        }
    }

    pub const fn neutral() -> Self {
        Self::new(true)
    }

    pub fn is_neutral(&self) -> bool {
        *self == Self::neutral()
    }

    pub fn has_slider_adjustment(&self) -> bool {
        self.brightness != 0.0 || self.contrast != 0.0 || self.warmth != 0.0 || self.colour != 0.0
    }
}
