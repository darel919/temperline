// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use temperline_model::{ByteSource, MediaError};

use crate::demux::{ProgramStream, VIDEO_STREAM};

const MAXIMUM_UNIT_BYTES: usize = 1 << 21;
const COMPACT_AFTER: usize = 1 << 18;

pub(crate) struct Unit<'a> {
    pub(crate) code: u8,
    pub(crate) body: &'a [u8],
    pub(crate) pts: Option<i64>,
}

pub(crate) struct ElementaryStream {
    demuxer: ProgramStream,
    buffer: Vec<u8>,
    head: usize,
    scanned: usize,
    absolute: usize,
    marks: VecDeque<(usize, i64)>,
    finished: bool,
}

impl ElementaryStream {
    pub(crate) fn new(source: Arc<dyn ByteSource>, position: u64) -> Self {
        Self {
            demuxer: ProgramStream::new(source, position),
            buffer: Vec::new(),
            head: 0,
            scanned: 0,
            absolute: 0,
            marks: VecDeque::new(),
            finished: false,
        }
    }

    pub(crate) fn next_unit(&mut self) -> Result<Option<Unit<'_>>, MediaError> {
        self.compact();
        let Some((start, body)) = self.bounds()? else {
            return Ok(None);
        };
        let code = self.buffer[start + 3];
        let pts = if code == 0 {
            self.take_timestamp(self.absolute + start)
        } else {
            None
        };
        self.head = body.end;
        Ok(Some(Unit {
            code,
            body: &self.buffer[body],
            pts,
        }))
    }

    fn bounds(&mut self) -> Result<Option<(usize, Range<usize>)>, MediaError> {
        loop {
            let Some(start) = self.start_code(self.head)? else {
                return Ok(None);
            };
            let end = match self.start_code(start + 4)? {
                Some(end) => Some(end),
                None => {
                    (self.finished && self.buffer.len() >= start + 4).then_some(self.buffer.len())
                }
            };
            match end {
                Some(end) if end >= start + 4 => return Ok(Some((start, start + 4..end))),
                _ if self.finished => return Ok(None),
                _ => {}
            }
        }
    }

    fn start_code(&mut self, position: usize) -> Result<Option<usize>, MediaError> {
        let mut index = if position == self.head {
            position
        } else {
            position.max(self.scanned)
        };
        loop {
            while index + 3 < self.buffer.len() {
                if self.buffer[index + 2] > 1 {
                    index += 3;
                } else if self.buffer[index + 2] == 1
                    && self.buffer[index] == 0
                    && self.buffer[index + 1] == 0
                {
                    return Ok(Some(index));
                } else {
                    index += 1;
                }
            }
            self.scanned = index;
            if self.buffer.len().saturating_sub(position) > MAXIMUM_UNIT_BYTES {
                return Ok(Some(index));
            }
            if !self.fill()? {
                return Ok(None);
            }
        }
    }

    fn fill(&mut self) -> Result<bool, MediaError> {
        while let Some(packet) = self.demuxer.next_packet()? {
            if packet.stream_id != VIDEO_STREAM {
                continue;
            }
            if let Some(pts) = packet.pts {
                self.marks
                    .push_back((self.absolute + self.buffer.len(), pts));
                if self.marks.len() > MAXIMUM_UNIT_BYTES / 64 {
                    self.marks.pop_front();
                }
            }
            self.buffer.extend_from_slice(&packet.payload);
            return Ok(true);
        }
        self.finished = true;
        Ok(false)
    }

    fn take_timestamp(&mut self, offset: usize) -> Option<i64> {
        let index = self.marks.iter().rposition(|&(mark, _)| mark <= offset)?;
        self.marks.drain(..=index).next_back().map(|(_, pts)| pts)
    }

    fn compact(&mut self) {
        if self.head <= COMPACT_AFTER {
            return;
        }
        self.buffer.drain(..self.head);
        self.absolute += self.head;
        self.scanned = self.scanned.saturating_sub(self.head);
        self.head = 0;
    }
}
