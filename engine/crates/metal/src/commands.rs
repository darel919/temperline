// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::ptr::NonNull;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBarrierScope, MTLCommandBuffer, MTLCommandBufferStatus, MTLCommandEncoder, MTLCommandQueue,
    MTLComputeCommandEncoder, MTLComputePipelineState, MTLDispatchType, MTLSize,
};

use crate::device::Context;
use crate::image::Texture;
use crate::kernel::Kernel;
use crate::neural_worker::Timeline;

pub(crate) type Buffer = Retained<ProtocolObject<dyn MTLCommandBuffer>>;
type Encoder = Retained<ProtocolObject<dyn MTLComputeCommandEncoder>>;

#[derive(Clone, Copy)]
pub(crate) enum Bind<'a> {
    Read(&'a Texture),
    Write(&'a Texture),
}

#[derive(Clone, Copy)]
pub(crate) struct Grid {
    pub threads: (usize, usize),
    pub group: Option<(usize, usize)>,
}

struct Open {
    buffer: Buffer,
    encoder: Encoder,
}

pub(crate) struct Commands {
    open: Option<Open>,
    in_flight: VecDeque<(u64, Buffer)>,
    serial: u64,
    completed: u64,
    failed: bool,
    read: Vec<u64>,
    written: Vec<u64>,
}

fn encoder(buffer: &ProtocolObject<dyn MTLCommandBuffer>) -> Option<Encoder> {
    autoreleasepool(|_| buffer.computeCommandEncoderWithDispatchType(MTLDispatchType::Concurrent))
}

impl Commands {
    pub fn new() -> Self {
        Self {
            open: None,
            in_flight: VecDeque::new(),
            serial: 1,
            completed: 0,
            failed: false,
            read: Vec::with_capacity(64),
            written: Vec::with_capacity(64),
        }
    }

    pub fn latest(&self) -> u64 {
        if self.open.is_some() {
            self.serial
        } else {
            self.serial - 1
        }
    }

    pub fn completed(&mut self) -> u64 {
        while let Some((serial, buffer)) = self.in_flight.front() {
            let status = buffer.status();
            if status != MTLCommandBufferStatus::Completed
                && status != MTLCommandBufferStatus::Error
            {
                break;
            }
            self.failed |= status == MTLCommandBufferStatus::Error;
            self.completed = *serial;
            self.in_flight.pop_front();
        }
        self.completed
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    pub fn fail(&mut self) {
        self.failed = true;
    }

    pub fn current(&mut self, context: &Context) -> Option<(u64, Buffer)> {
        self.begin(context);
        let open = self.open.as_ref()?;
        Some((self.serial, open.buffer.clone()))
    }

    fn begin(&mut self, context: &Context) {
        if self.open.is_some() {
            return;
        }
        self.open = autoreleasepool(|_| {
            let buffer = context.queue.commandBuffer()?;
            let encoder = encoder(&buffer)?;
            Some(Open { buffer, encoder })
        });
        self.failed |= self.open.is_none();
    }

    fn order(&mut self, binds: &[Bind<'_>]) -> bool {
        let conflicts = binds.iter().any(|bind| match bind {
            Bind::Read(texture) => self.written.contains(&texture.id),
            Bind::Write(texture) => {
                self.written.contains(&texture.id) || self.read.contains(&texture.id)
            }
        });
        if conflicts {
            self.read.clear();
            self.written.clear();
        }
        for bind in binds {
            match bind {
                Bind::Read(texture) => self.read.push(texture.id),
                Bind::Write(texture) => self.written.push(texture.id),
            }
        }
        conflicts
    }

    pub fn dispatch(
        &mut self,
        context: &Context,
        kernel: Kernel,
        binds: &[Bind<'_>],
        parameters: &[u8],
        grid: Grid,
    ) {
        self.begin(context);
        let barrier = self.order(binds);
        let (Some(open), Some(pipeline)) = (&self.open, context.pipeline(kernel)) else {
            self.failed = true;
            return;
        };
        if grid
            .group
            .is_some_and(|(width, _)| pipeline.threadExecutionWidth() != width)
        {
            self.failed = true;
            return;
        }
        let encoder = &open.encoder;
        if barrier {
            encoder.memoryBarrierWithScope(MTLBarrierScope::Textures);
        }
        autoreleasepool(|_| {
            encoder.setComputePipelineState(pipeline);
            for (index, bind) in binds.iter().enumerate() {
                let (Bind::Read(texture) | Bind::Write(texture)) = bind;
                // SAFETY: the binds are listed in the kernel's texture index order.
                unsafe { encoder.setTexture_atIndex(Some(&texture.raw), index) };
            }
            if let Some(bytes) = NonNull::new(parameters.as_ptr().cast_mut())
                && !parameters.is_empty()
            {
                // SAFETY: Metal copies exactly the slice's length before this call returns.
                unsafe {
                    encoder.setBytes_length_atIndex(bytes.cast(), parameters.len(), 0);
                }
            }
            let (width, height) = grid.group.unwrap_or_else(|| {
                let width = pipeline.threadExecutionWidth();
                let height = (pipeline.maxTotalThreadsPerThreadgroup() / width).max(1);
                (width, height)
            });
            encoder.dispatchThreads_threadsPerThreadgroup(
                MTLSize {
                    width: grid.threads.0,
                    height: grid.threads.1,
                    depth: 1,
                },
                MTLSize {
                    width,
                    height,
                    depth: 1,
                },
            );
        });
    }

    pub fn wait_for(&mut self, context: &Context, timeline: &Timeline, value: u64) {
        self.begin(context);
        let Some(open) = &mut self.open else {
            return;
        };
        open.encoder.endEncoding();
        let event = ProtocolObject::from_ref(&*timeline.0);
        open.buffer.encodeWaitForEvent_value(event, value);
        match encoder(&open.buffer) {
            Some(encoder) => open.encoder = encoder,
            None => self.failed = true,
        }
        self.read.clear();
        self.written.clear();
    }

    pub fn submit_signalling(&mut self, timeline: &Timeline, value: u64) {
        let Some(open) = self.open.take() else {
            return self.fail();
        };
        open.encoder.endEncoding();
        let event = ProtocolObject::from_ref(&*timeline.0);
        open.buffer.encodeSignalEvent_value(event, value);
        self.commit(open.buffer);
    }

    pub fn submit(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        open.encoder.endEncoding();
        self.commit(open.buffer);
    }

    fn commit(&mut self, buffer: Buffer) {
        buffer.commit();
        self.in_flight.push_back((self.serial, buffer));
        self.serial += 1;
        self.read.clear();
        self.written.clear();
        self.completed();
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        if let Some(open) = &self.open {
            open.encoder.endEncoding();
        }
    }
}
