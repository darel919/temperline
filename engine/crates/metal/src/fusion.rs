// SPDX-License-Identifier: AGPL-3.0-only

use temperline_gpu::{FusionInput, FusionParameters};

use crate::MetalBackend;
use crate::commands::Bind::{Read, Write};
use crate::image::MetalImage;
use crate::kernel::Kernel;
use crate::parameters::Parameters;

pub(crate) const REFERENCES: usize = 6;
const PAIR: usize = 2;
const CELL: usize = 8;
const CELL_APRON: usize = 4;
const CELL_THREADS: usize = 32;

impl MetalBackend {
    pub(crate) fn fuse_cells(
        &mut self,
        input: &FusionInput<'_, MetalImage>,
        settings: &FusionParameters,
        target: &mut MetalImage,
    ) {
        let cells = |side: usize| (side + CELL_APRON).div_ceil(CELL);
        let (columns, rows) = (cells(target.width()), cells(target.height()));
        self.fuse_planes(
            Kernel::FuseCells,
            [input],
            settings,
            [target],
            (columns * CELL_THREADS, rows),
            Some((CELL_THREADS, 1)),
        );
    }

    pub(crate) fn fuse_chroma(
        &mut self,
        inputs: &[FusionInput<'_, MetalImage>; 2],
        settings: &FusionParameters,
        targets: [&mut MetalImage; 2],
    ) {
        let [first, second] = inputs;
        let [one, two] = targets;
        let grid = (one.width(), one.height().div_ceil(2));
        self.fuse_planes(
            Kernel::FuseChroma,
            [first, second],
            settings,
            [one, two],
            grid,
            None,
        );
    }

    fn fuse_planes<const PLANES: usize>(
        &mut self,
        kernel: Kernel,
        inputs: [&FusionInput<'_, MetalImage>; PLANES],
        settings: &FusionParameters,
        targets: [&mut MetalImage; PLANES],
        grid: (usize, usize),
        group: Option<(usize, usize)>,
    ) {
        let Some(first) = inputs.first() else {
            return;
        };
        let count = first.references.len().min(REFERENCES);
        let references = &first.references[..count];
        let values = Parameters::new()
            .int(settings.parity as i32)
            .int(count as i32)
            .floats(&[
                settings.plane_scale,
                settings.block_sigma,
                settings.local_sigma,
                settings.spatial_weight,
                settings.comb_threshold,
            ])
            .ints::<REFERENCES>(references.iter().map(|item| item.parity as i32))
            .slots::<REFERENCES>(references.iter().map(|item| item.weight))
            .ints::<REFERENCES>(references.iter().map(|item| item.distance));
        let dummy = self.dummy.clone();
        let mut binds = [Read(&dummy); 2 * PAIR + PAIR * REFERENCES + REFERENCES];
        let vectors_at = 2 * PLANES + PLANES * REFERENCES;
        for (plane, (input, target)) in inputs.iter().zip(&targets).enumerate() {
            binds[plane] = Read(&input.guess.texture);
            binds[PLANES + plane] = Write(&target.texture);
            for slot in 0..REFERENCES {
                let item = input.references.get(slot);
                binds[2 * PLANES + slot * PLANES + plane] =
                    Read(item.map_or(&input.guess.texture, |item| &item.plane.texture));
            }
        }
        for (slot, item) in references.iter().enumerate() {
            binds[vectors_at + slot] = Read(&item.vectors.texture);
        }
        self.dispatch_grid(
            kernel,
            &binds[..vectors_at + REFERENCES],
            values,
            grid,
            group,
        );
    }
}
