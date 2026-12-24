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

pub(crate) type Buffer = Retained<ProtocolObject<dyn MTLCommandBuffer>>;
type Encoder = Retained<ProtocolObject<dyn MTLComputeCommandEncoder>>;

#[derive(Clone, Copy)]
pub(crate) enum Bind<'a> {
    Read(&'a Texture),
    Write(&'a Texture),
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
            let encoder =
                buffer.computeCommandEncoderWithDispatchType(MTLDispatchType::Concurrent)?;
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
        grid: (usize, usize),
    ) {
        self.begin(context);
        let barrier = self.order(binds);
        let (Some(open), Some(pipeline)) = (&self.open, context.pipeline(kernel)) else {
            self.failed = true;
            return;
        };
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
            let width = pipeline.threadExecutionWidth();
            let height = (pipeline.maxTotalThreadsPerThreadgroup() / width).max(1);
            encoder.dispatchThreads_threadsPerThreadgroup(
                MTLSize {
                    width: grid.0,
                    height: grid.1,
                    depth: 1,
                },
                MTLSize {
                    width,
                    height,
                    depth: 1,
                },
            );
        });
        if std::env::var_os("TPROF").is_some() {
            let Some(open) = self.open.take() else { return; };
            open.encoder.endEncoding();
            let started = std::time::Instant::now();
            open.buffer.commit();
            open.buffer.waitUntilCompleted();
            let _ = started;
            let (from, to): (f64, f64) = unsafe {
                (objc2::msg_send![&*open.buffer, GPUStartTime], objc2::msg_send![&*open.buffer, GPUEndTime])
            };
            let spent = to - from;
            static TOTAL: std::sync::Mutex<Vec<(usize, f64, usize)>> = std::sync::Mutex::new(Vec::new());
            let mut total = TOTAL.lock().unwrap_or_else(|e| e.into_inner());
            let key = kernel as usize;
            match total.iter_mut().find(|item| item.0 == key) {
                Some(item) => { item.1 += spent; item.2 += 1; }
                None => total.push((key, spent, 1)),
            }
            let calls: usize = total.iter().map(|i| i.2).sum();
            if calls % 2000 == 0 {
                let line: Vec<String> = total.iter().map(|i| format!("{}={:.3}", Kernel::NAMES[i.0], i.1)).collect();
                let all: f64 = total.iter().map(|i| i.1).sum();
                eprintln!("PROF {calls} total={all:.3} {}", line.join(" "));
            }
            self.in_flight.push_back((self.serial, open.buffer));
            self.serial += 1;
            self.read.clear();
            self.written.clear();
        }
    }

    pub fn submit(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        open.encoder.endEncoding();
        open.buffer.commit();
        self.in_flight.push_back((self.serial, open.buffer));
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
