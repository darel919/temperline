// SPDX-License-Identifier: AGPL-3.0-only

use objc2_metal::MTLPixelFormat;
use temperline_gpu::ScaleParameters;

use crate::MetalBackend;
use crate::commands::Bind::{Read, Write};
use crate::image::{MetalImage, Shape, Texture};
use crate::kernel::Kernel;
use crate::parameters::Parameters;

const WEIGHT_ROWS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeightKey {
    scale: u32,
    offset: u32,
    length: usize,
}

impl MetalBackend {
    pub(crate) fn scale_plane(
        &mut self,
        source: &MetalImage,
        settings: ScaleParameters,
        target: &MetalImage,
    ) {
        let length = if settings.vertical {
            target.height()
        } else {
            target.width()
        };
        let values = Parameters::new()
            .floats(&[settings.scale, settings.offset])
            .int(i32::from(settings.vertical));
        let Some(table) = self.weights_for(settings, values, length) else {
            return self.commands.fail();
        };
        let kernel = if settings.vertical {
            Kernel::ScaleDown
        } else {
            Kernel::ScaleAcross
        };
        let binds = [Read(&source.texture), Write(&target.texture), Read(&table)];
        self.dispatch(kernel, &binds, values, &target.texture);
    }

    fn weights_for(
        &mut self,
        settings: ScaleParameters,
        values: Parameters,
        length: usize,
    ) -> Option<Texture> {
        let key = WeightKey {
            scale: settings.scale.to_bits(),
            offset: settings.offset.to_bits(),
            length,
        };
        if let Some((_, table)) = self.weights.iter().find(|(known, _)| *known == key) {
            return Some(table.clone());
        }
        let shape = Shape::flat(MTLPixelFormat::RGBA16Float, length, WEIGHT_ROWS);
        let table = self.textures.create(shape).ok()?;
        self.dispatch(Kernel::ScaleWeights, &[Write(&table)], values, &table);
        self.weights.push((key, table.clone()));
        Some(table)
    }
}
