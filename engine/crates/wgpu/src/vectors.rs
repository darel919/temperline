// SPDX-License-Identifier: AGPL-3.0-only

use crate::WgpuBackend;
use crate::image::WgpuImage;

const TEXEL_BYTES: usize = 8;

impl WgpuBackend {
    pub(crate) fn write_motion(&mut self, vectors: &[[f32; 4]], target: &WgpuImage) {
        if vectors.len() != target.width * target.height {
            return;
        }
        let bytes: Vec<u8> = vectors
            .as_flattened()
            .iter()
            .flat_map(|&value| half(value).to_le_bytes())
            .collect();
        self.submit();
        target.write(&self.gpu.queue, &bytes, TEXEL_BYTES);
    }
}

fn half(value: f32) -> u16 {
    const SMALLEST_NORMAL: u32 = 0x3880_0000;
    const FIRST_OVERFLOW: u32 = 0x477f_f000;
    const REBIAS: u32 = 0x3800_0000;
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let magnitude = bits & 0x7fff_ffff;
    let encoded = if magnitude < SMALLEST_NORMAL {
        (value.abs() * 16_777_216.0).round_ties_even() as u16
    } else if magnitude >= FIRST_OVERFLOW {
        0x7c00
    } else {
        ((magnitude - REBIAS + 0x0fff + ((magnitude >> 13) & 1)) >> 13) as u16
    };
    sign | encoded
}

#[cfg(test)]
mod tests {
    use super::half;

    #[test]
    fn halves_are_exact_for_vectors_and_round_match_errors_to_nearest() {
        for (value, bits) in [
            (0.0, 0x0000),
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (0.125, 0x3000),
            (-63.875, 0xd3fc),
            (65504.0, 0x7bff),
            (65520.0, 0x7c00),
            (1.0 + 1.0 / 2048.0, 0x3c00),
            (1.0 + 3.0 / 2048.0, 0x3c02),
            (1.0 / 16_777_216.0, 0x0001),
        ] {
            assert_eq!(half(value), bits, "{value}");
        }
    }
}
