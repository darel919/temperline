// SPDX-License-Identifier: AGPL-3.0-only

use objc2_metal::{MTLCommandBuffer, MTLCommandBufferStatus, MTLPixelFormat};
use temperline_gpu::{EngineError, StoredPlanes};

use crate::MetalBackend;
use crate::commands::{Bind, Buffer};
use crate::image::{Shape, Texture};
use crate::kernel::Kernel;
use crate::parameters::Parameters;

pub struct MetalPending {
    planes: [Texture; 2],
    buffer: Buffer,
    serial: u64,
}

// SAFETY: a committed command buffer and its textures may be awaited and read from any one thread.
unsafe impl Send for MetalPending {}

impl MetalBackend {
    fn output(&mut self, shape: Shape) -> Result<Texture, EngineError> {
        match self
            .spare_outputs
            .iter()
            .position(|spare| spare.shape == shape)
        {
            Some(index) => Ok(self.spare_outputs.swap_remove(index)),
            None => self.textures.create(shape),
        }
    }

    fn store_plane(&mut self, source: &Texture, ten_bit: bool) -> Result<Texture, EngineError> {
        let two = source.shape.format == MTLPixelFormat::RG16Float;
        let format = match (ten_bit, two) {
            (false, false) => MTLPixelFormat::R8Unorm,
            (false, true) => MTLPixelFormat::RG8Unorm,
            (true, false) => MTLPixelFormat::R16Unorm,
            (true, true) => MTLPixelFormat::RG16Unorm,
        };
        let shape = Shape::flat(format, source.shape.width, source.shape.height).shared();
        let target = self.output(shape)?;
        let parameters = if ten_bit {
            Parameters::new().floats(&[1020.0, 1023.0, 64.0 / 65535.0])
        } else {
            Parameters::new().floats(&[255.0, 255.0, 1.0 / 255.0])
        };
        let binds = [Bind::Read(source), Bind::Write(&target)];
        self.dispatch(Kernel::Store, &binds, parameters, &target);
        Ok(target)
    }

    pub(crate) fn queue_store(
        &mut self,
        luma: &Texture,
        chroma: &Texture,
        ten_bit: bool,
    ) -> Result<MetalPending, EngineError> {
        let planes = [
            self.store_plane(luma, ten_bit)?,
            self.store_plane(chroma, ten_bit)?,
        ];
        let (serial, buffer) = self
            .commands
            .current(&self.context)
            .ok_or(EngineError::RenderFailed)?;
        Ok(MetalPending {
            planes,
            buffer,
            serial,
        })
    }

    pub(crate) fn fetch(&mut self, pending: MetalPending) -> Result<StoredPlanes, EngineError> {
        if pending.serial == self.commands.latest() {
            self.commands.submit();
        }
        pending.buffer.waitUntilCompleted();
        self.commands.completed();
        if pending.buffer.status() == MTLCommandBufferStatus::Error
            || self.commands.failed()
            || self.upscaling.failed()
        {
            return Err(EngineError::RenderFailed);
        }
        let [first, second] = &pending.planes;
        let stored = StoredPlanes {
            luma: first.read(),
            chroma: second.read(),
        };
        self.spare_outputs.extend(pending.planes);
        Ok(stored)
    }
}
