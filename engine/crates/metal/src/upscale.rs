// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;

use objc2_core_foundation::CFRetained;
use objc2_core_video::CVMetalTextureCache;
use temperline_gpu::EngineError;
use temperline_model::Raster;

use crate::MetalBackend;
use crate::commands::Bind::{Read, Write};
use crate::frame_processor::{ScalerJob, ScalerSession};
use crate::image::{Texture, Textures};
use crate::kernel::Kernel;
use crate::neural_worker::NeuralWorker;
use crate::parameters::Parameters;
use crate::surface::{Surface, texture_cache};

const FACTOR: usize = 2;
const HOLD: usize = 3;
const VIDEO_RANGE_STORE: [f32; 3] = [255.0, 255.0, 1.0 / 255.0];

struct Slot {
    source: Surface,
    enlarged: Surface,
    job: ScalerJob,
    waiting: bool,
    last_used: u64,
}

struct Ticket {
    slot: usize,
    number: u64,
}

pub(crate) struct Upscaler {
    worker: NeuralWorker<ScalerJob>,
    cache: CFRetained<CVMetalTextureCache>,
    size: Raster,
    slots: Vec<Slot>,
    tickets: VecDeque<Ticket>,
}

pub(crate) enum Upscaling {
    Off,
    Untried,
    Ready(Box<Upscaler>),
}

impl Upscaling {
    pub fn failed(&self) -> bool {
        matches!(self, Self::Ready(upscaler) if upscaler.worker.failed())
    }
}

impl Slot {
    fn new(
        textures: &mut Textures,
        cache: &CVMetalTextureCache,
        Raster { width, height }: Raster,
    ) -> Result<Self, EngineError> {
        let source = Surface::new(textures, cache, width, height)?;
        let enlarged = Surface::new(textures, cache, width * FACTOR, height * FACTOR)?;
        let job = ScalerJob::new(&source.buffer, &enlarged.buffer)
            .ok_or(EngineError::AllocationFailed)?;
        Ok(Self {
            source,
            enlarged,
            job,
            waiting: false,
            last_used: 0,
        })
    }
}

impl Upscaler {
    fn new(textures: &Textures, size: Raster) -> Option<Self> {
        let session = ScalerSession::start(size.width, size.height, FACTOR)?;
        let worker = NeuralWorker::start(&textures.device, move |job| session.run(job))?;
        Some(Self {
            worker,
            cache: texture_cache(textures).ok()?,
            size,
            slots: Vec::new(),
            tickets: VecDeque::new(),
        })
    }

    fn reserve(&mut self, textures: &mut Textures, completed: u64) -> Result<usize, EngineError> {
        let free = self
            .slots
            .iter()
            .position(|slot| !slot.waiting && slot.last_used <= completed);
        if let Some(index) = free {
            return Ok(index);
        }
        let slot = Slot::new(textures, &self.cache, self.size)?;
        self.slots.push(slot);
        Ok(self.slots.len() - 1)
    }
}

impl MetalBackend {
    pub(crate) fn open_upscaler(&mut self, size: Raster) -> usize {
        self.upscaling = match std::mem::replace(&mut self.upscaling, Upscaling::Off) {
            Upscaling::Untried => Upscaler::new(&self.textures, size)
                .map_or(Upscaling::Off, |upscaler| {
                    Upscaling::Ready(Box::new(upscaler))
                }),
            known => known,
        };
        match &self.upscaling {
            Upscaling::Ready(upscaler) if upscaler.size == size => HOLD,
            _ => 0,
        }
    }

    pub(crate) fn start_upscale(&mut self, [luma, cb, cr]: [&Texture; 3]) {
        let completed = self.commands.completed();
        let Upscaling::Ready(upscaler) = &mut self.upscaling else {
            return self.commands.fail();
        };
        let Ok(index) = upscaler.reserve(&mut self.textures, completed) else {
            return self.commands.fail();
        };
        let slot = &mut upscaler.slots[index];
        slot.waiting = true;
        let (number, job) = (upscaler.worker.next_ticket(), slot.job.clone());
        let targets = [slot.source.luma.clone(), slot.source.chroma.clone()];
        upscaler.tickets.push_back(Ticket {
            slot: index,
            number,
        });
        let store = Parameters::new().floats(&VIDEO_RANGE_STORE);
        let [luma_target, chroma_target] = &targets;
        let luma = [Read(luma), Write(luma_target)];
        self.dispatch(Kernel::Store, &luma, store, luma_target);
        let chroma = [Read(cb), Read(cr), Write(chroma_target)];
        self.dispatch(Kernel::StorePair, &chroma, Parameters::new(), chroma_target);
        if let Upscaling::Ready(upscaler) = &self.upscaling {
            self.commands
                .submit_signalling(&upscaler.worker.ready, number);
            upscaler.worker.send(job, number);
        }
    }

    pub(crate) fn abandon_upscales(&mut self) {
        let Upscaling::Ready(upscaler) = &mut self.upscaling else {
            return;
        };
        for ticket in upscaler.tickets.drain(..) {
            let slot = &mut upscaler.slots[ticket.slot];
            slot.waiting = false;
            slot.last_used = self.commands.latest();
        }
    }

    pub(crate) fn finish_upscale(&mut self, detail: &Texture, share: f32, target: &Texture) {
        let Upscaling::Ready(upscaler) = &mut self.upscaling else {
            return self.commands.fail();
        };
        let Some(ticket) = upscaler.tickets.pop_front() else {
            return self.commands.fail();
        };
        self.commands
            .wait_for(&self.context, &upscaler.worker.done, ticket.number);
        let slot = &mut upscaler.slots[ticket.slot];
        slot.waiting = false;
        slot.last_used = self.commands.latest();
        let enlarged = slot.enlarged.luma.clone();
        let binds = [Read(detail), Read(&enlarged), Write(target)];
        let share = Parameters::new().float(share);
        self.dispatch(Kernel::Blend, &binds, share, target);
    }
}
