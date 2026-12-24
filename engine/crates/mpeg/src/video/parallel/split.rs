// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};

use temperline_model::MediaError;

use super::message::{Batch, Input, Job, Output};
use super::picture_info::{FieldPairing, PictureInfo, inspect};
use crate::video::headers::CodingType;
use crate::video::stream::ElementaryStream;

const INPUT_DEPTH: usize = 96;
const OUTPUT_DEPTH: usize = 24;
const MINIMUM_PICTURES: usize = 10;
const MAXIMUM_BATCH_BYTES: usize = 1 << 22;
const MAXIMUM_BATCH_UNITS: usize = 1 << 12;
const MAXIMUM_HELD: usize = 16;

struct Stopped;

struct Splitter {
    jobs: Sender<Job>,
    order: SyncSender<Receiver<Output>>,
    current: SyncSender<Input>,
    previous: Option<SyncSender<Input>>,
    pairing: FieldPairing,
    pictures: usize,
    sequence: Option<Arc<Batch>>,
    matrices: Vec<Arc<Batch>>,
    held: Vec<Arc<Batch>>,
}

pub(super) fn run(
    mut stream: ElementaryStream,
    jobs: Sender<Job>,
    order: SyncSender<Receiver<Output>>,
) {
    let Ok(current) = open(&jobs, &order) else {
        return;
    };
    let mut splitter = Splitter {
        jobs,
        order,
        current,
        previous: None,
        pairing: FieldPairing::default(),
        pictures: 0,
        sequence: None,
        matrices: Vec::new(),
        held: Vec::new(),
    };
    drop(match splitter.split(&mut stream) {
        Ok(Ok(())) => splitter.end(Input::EndOfStream),
        Ok(Err(error)) => splitter.fail(error),
        Err(Stopped) => Ok(()),
    });
}

fn open(
    jobs: &Sender<Job>,
    order: &SyncSender<Receiver<Output>>,
) -> Result<SyncSender<Input>, Stopped> {
    let (input, input_end) = sync_channel(INPUT_DEPTH);
    let (output, output_end) = sync_channel(OUTPUT_DEPTH);
    order.send(output_end).map_err(|_| Stopped)?;
    jobs.send(Job {
        input: input_end,
        output,
    })
    .map_err(|_| Stopped)?;
    Ok(input)
}

fn send(to: &SyncSender<Input>, message: Input) -> Result<(), Stopped> {
    to.send(message).map_err(|_| Stopped)
}

impl Splitter {
    fn split(&mut self, stream: &mut ElementaryStream) -> Result<Result<(), MediaError>, Stopped> {
        let mut batch = Batch::default();
        loop {
            let unit = match stream.next_unit() {
                Ok(Some(unit)) => unit,
                Ok(None) => break,
                Err(error) => return Ok(Err(error)),
            };
            let (bytes, units) = batch.size();
            let boundary = matches!(unit.code, 0x00 | 0xB3 | 0xB7 | 0xB8);
            let oversized = bytes >= MAXIMUM_BATCH_BYTES || units >= MAXIMUM_BATCH_UNITS;
            if (boundary || oversized) && !batch.is_empty() {
                self.route(std::mem::take(&mut batch))?;
            }
            batch.push(&unit);
        }
        if !batch.is_empty() {
            self.route(batch)?;
        }
        Ok(Ok(()))
    }

    fn route(&mut self, batch: Batch) -> Result<(), Stopped> {
        let batch = Arc::new(batch);
        let picture = inspect(&batch);
        let second_field = picture
            .as_ref()
            .is_some_and(|picture| self.pairing.completes_frame(picture));
        self.remember(&batch);
        self.pictures += usize::from(picture.is_some());
        if self.previous.is_some() {
            return self.route_overlap(batch, picture, second_field);
        }
        let starts_chunk = self.pictures > MINIMUM_PICTURES
            && !second_field
            && picture.is_some_and(|picture| picture.coding_type == CodingType::Intra);
        if starts_chunk {
            return self.cut(batch);
        }
        send(&self.current, Input::Units(batch))
    }

    fn route_overlap(
        &mut self,
        batch: Arc<Batch>,
        picture: Option<PictureInfo>,
        second_field: bool,
    ) -> Result<(), Stopped> {
        let is_anchor = picture
            .as_ref()
            .is_some_and(|picture| picture.coding_type != CodingType::Bidirectional);
        if second_field && is_anchor {
            self.send_previous(batch.clone())?;
            return send(&self.current, Input::Units(batch));
        }
        if is_anchor {
            self.close_previous(Input::EndOfChunk)?;
            return send(&self.current, Input::Units(batch));
        }
        if picture.is_none() {
            if self.held.len() == MAXIMUM_HELD {
                self.held.remove(0);
            }
            self.held.push(batch.clone());
        }
        self.send_previous(batch)
    }

    fn send_previous(&self, batch: Arc<Batch>) -> Result<(), Stopped> {
        self.previous
            .as_ref()
            .map_or(Ok(()), |previous| send(previous, Input::Units(batch)))
    }

    fn close_previous(&mut self, ending: Input) -> Result<(), Stopped> {
        if let Some(previous) = self.previous.take() {
            send(&previous, ending)?;
        }
        for batch in std::mem::take(&mut self.held) {
            send(&self.current, Input::Units(batch))?;
        }
        Ok(())
    }

    fn cut(&mut self, batch: Arc<Batch>) -> Result<(), Stopped> {
        let next = open(&self.jobs, &self.order)?;
        for prelude in self.sequence.iter().chain(&self.matrices) {
            send(&next, Input::Units(prelude.clone()))?;
        }
        send(&next, Input::Units(batch.clone()))?;
        self.previous = Some(std::mem::replace(&mut self.current, next));
        self.pictures = 1;
        self.send_previous(batch)
    }

    fn remember(&mut self, batch: &Arc<Batch>) {
        let mut units = batch.units();
        if units.next().is_some_and(|unit| unit.code == 0xB3) {
            self.sequence = Some(batch.clone());
            self.matrices.clear();
            return;
        }
        if batch
            .units()
            .any(|unit| unit.code == 0xB5 && unit.body.first().is_some_and(|id| id >> 4 == 3))
        {
            let mut extensions = Batch::default();
            for unit in batch.units().filter(|unit| unit.code == 0xB5) {
                if unit.body.first().is_some_and(|id| id >> 4 == 3) {
                    extensions.push(&unit);
                }
            }
            if self.matrices.len() == MAXIMUM_HELD {
                self.matrices.remove(0);
            }
            self.matrices.push(Arc::new(extensions));
        }
    }

    fn end(&mut self, ending: Input) -> Result<(), Stopped> {
        self.close_previous(Input::EndOfChunk)?;
        send(&self.current, ending)
    }

    fn fail(&mut self, error: MediaError) -> Result<(), Stopped> {
        self.end(Input::Abandon)?;
        let (output, output_end) = sync_channel(1);
        output.send(Output::Failed(error)).map_err(|_| Stopped)?;
        self.order.send(output_end).map_err(|_| Stopped)
    }
}
