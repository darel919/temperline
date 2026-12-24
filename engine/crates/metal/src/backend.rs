// SPDX-License-Identifier: AGPL-3.0-only

use objc2_metal::MTLPixelFormat;
use temperline_colour::ColourTable;
use temperline_gpu::EngineError;

use crate::commands::{Bind, Commands, Grid};
use crate::device::Context;
use crate::image::{Ring, Shape, Texture, Textures};
use crate::kernel::Kernel;
use crate::parameters::Parameters;
use crate::scaling::WeightKey;
use crate::upscale::Upscaling;

pub(crate) const TABLE_SIZE: usize = 33;

pub struct MetalBackend {
    pub(crate) context: Context,
    pub(crate) textures: Textures,
    pub(crate) commands: Commands,
    pub(crate) dummy: Texture,
    pub(crate) table: Texture,
    pub(crate) tables: Ring,
    pub(crate) spare_outputs: Vec<Texture>,
    pub(crate) weights: Vec<(WeightKey, Texture)>,
    pub(crate) upscaling: Upscaling,
}

// SAFETY: every Metal object is owned by this value and only reached through `&mut self`.
unsafe impl Send for MetalBackend {}

impl MetalBackend {
    pub fn new() -> Result<Self, EngineError> {
        let context = Context::new()?;
        let mut textures = Textures::new(context.device.clone());
        let dummy = textures.create(Shape::flat(MTLPixelFormat::R16Float, 1, 1))?;
        let table = textures.create(table_shape())?;
        Ok(Self {
            context,
            textures,
            commands: Commands::new(),
            dummy,
            table,
            tables: Ring::default(),
            spare_outputs: Vec::new(),
            weights: Vec::new(),
            upscaling: Upscaling::Untried,
        })
    }

    pub fn without_neural_upscaling() -> Result<Self, EngineError> {
        Ok(Self {
            upscaling: Upscaling::Off,
            ..Self::new()?
        })
    }

    pub(crate) fn dispatch(
        &mut self,
        kernel: Kernel,
        binds: &[Bind<'_>],
        parameters: Parameters,
        grid: &Texture,
    ) {
        let grid = (grid.shape.width, grid.shape.height);
        self.dispatch_grid(kernel, binds, parameters, grid, None);
    }

    pub(crate) fn dispatch_grid(
        &mut self,
        kernel: Kernel,
        binds: &[Bind<'_>],
        parameters: Parameters,
        grid: (usize, usize),
        group: Option<(usize, usize)>,
    ) {
        let grid = Grid {
            threads: grid,
            group,
        };
        self.commands
            .dispatch(&self.context, kernel, binds, parameters.as_bytes(), grid);
    }

    pub(crate) fn replace_table(&mut self, table: &ColourTable) {
        let latest = self.commands.latest();
        let completed = self.commands.completed();
        let next = self.tables.advance(
            &mut self.textures,
            table_shape(),
            &self.table,
            latest,
            completed,
        );
        let texels: Vec<[f32; 4]> = table
            .values
            .iter()
            .map(|&[y, cb, cr]| [y, cb, cr, 1.0])
            .collect();
        match next {
            Ok(next) if texels.len() == TABLE_SIZE.pow(3) => {
                next.write_volume(&texels);
                self.table = next;
            }
            _ => self.commands.fail(),
        }
    }
}

fn table_shape() -> Shape {
    Shape {
        depth: TABLE_SIZE,
        ..Shape::flat(MTLPixelFormat::RGBA32Float, TABLE_SIZE, TABLE_SIZE).shared()
    }
}
