// SPDX-License-Identifier: AGPL-3.0-only

use dispatch2::DispatchData;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLCommandQueue, MTLComputePipelineState, MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary,
};
use temperline_gpu::EngineError;

use crate::kernel::Kernel;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {}

const LIBRARY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/temperline.metallib"));

pub(crate) type Device = Retained<ProtocolObject<dyn MTLDevice>>;
pub(crate) type Queue = Retained<ProtocolObject<dyn MTLCommandQueue>>;
pub(crate) type Pipeline = Retained<ProtocolObject<dyn MTLComputePipelineState>>;

pub(crate) struct Context {
    pub device: Device,
    pub queue: Queue,
    pipelines: Vec<Pipeline>,
}

impl Context {
    pub fn new() -> Result<Self, EngineError> {
        let device = MTLCreateSystemDefaultDevice().ok_or(EngineError::RenderFailed)?;
        let queue = device.newCommandQueue().ok_or(EngineError::RenderFailed)?;
        let data = DispatchData::from_static_bytes(LIBRARY);
        let library = device
            .newLibraryWithData_error(&data)
            .map_err(|_| EngineError::RenderFailed)?;
        let pipelines = Kernel::NAMES
            .iter()
            .map(|name| {
                let function = library
                    .newFunctionWithName(&NSString::from_str(name))
                    .ok_or(EngineError::RenderFailed)?;
                device
                    .newComputePipelineStateWithFunction_error(&function)
                    .map_err(|_| EngineError::RenderFailed)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            device,
            queue,
            pipelines,
        })
    }

    pub fn pipeline(&self, kernel: Kernel) -> Option<&Pipeline> {
        self.pipelines.get(kernel as usize)
    }
}
