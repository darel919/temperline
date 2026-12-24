// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameCorrection {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub zoom: f32,
}

impl Default for FrameCorrection {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            angle: 0.0,
            zoom: 1.0,
        }
    }
}
