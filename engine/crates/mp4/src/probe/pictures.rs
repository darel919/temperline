// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;
use std::sync::Arc;

use temperline_model::{ByteSource, MediaError};
use temperline_mpeg::demux::{ProgramStream, VIDEO_STREAM};

use super::headers::{CodingType, Picture, Sequence, Structure, byte};

const WANTED_FRAMES: usize = 12;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub top_field_first: bool,
    pub repeat_first_field: bool,
    pub progressive: bool,
    pts: Option<i64>,
}

pub(crate) struct VideoHead {
    pub sequence: Sequence,
    pub frames: Vec<Frame>,
    pub origin: i64,
}

#[derive(Default)]
struct Assembler {
    sequence: Option<Sequence>,
    picture: Option<Picture>,
    first_field: Option<(Structure, Frame, CodingType)>,
    forward: bool,
    backward: Option<Frame>,
    closed_group: bool,
    ready: Vec<Frame>,
    origin: Option<i64>,
}

impl Assembler {
    fn consume(&mut self, code: u8, body: &[u8], pts: Option<i64>) -> Result<(), MediaError> {
        match code {
            0x00 => {
                self.finish_picture()?;
                self.picture = Picture::parse(body, pts);
            }
            0x01..=0xAF => {
                if let Some(picture) = self.picture.as_mut() {
                    picture.sliced = true;
                }
            }
            0xB3 => {
                self.finish_picture()?;
                self.read_sequence(body)?;
            }
            0xB5 => self.read_extension(body),
            0xB8 => {
                self.finish_picture()?;
                self.closed_group = byte(body, 3) & 0x40 != 0;
            }
            0xB7 => self.finish_picture()?,
            _ => {}
        }
        Ok(())
    }

    fn read_sequence(&mut self, body: &[u8]) -> Result<(), MediaError> {
        let mut header = Sequence::parse(body);
        if let Some(previous) = self.sequence {
            if previous.raster() != header.raster() {
                return Err(MediaError::Unreadable);
            }
            header.progressive = previous.progressive;
        }
        if !header.raster().is_supported() {
            return Err(MediaError::NotStandardDefinition);
        }
        self.sequence = Some(header);
        Ok(())
    }

    fn read_extension(&mut self, body: &[u8]) {
        match byte(body, 0) >> 4 {
            1 => {
                if let Some(sequence) = self.sequence.as_mut() {
                    sequence.extend(body);
                }
            }
            8 => {
                if let Some(picture) = self.picture.as_mut() {
                    picture.extend(body);
                }
            }
            _ => {}
        }
    }

    fn finish_picture(&mut self) -> Result<(), MediaError> {
        let Some(picture) = self.picture.take().filter(|picture| picture.sliced) else {
            return Ok(());
        };
        let Some(sequence) = self.sequence else {
            return Ok(());
        };
        if !picture.extended || sequence.chroma_format != 1 {
            return Err(MediaError::Unreadable);
        }
        if let Some((structure, frame, coding)) = self.first_field.take()
            && picture.structure != Structure::Frame
            && picture.structure != structure
        {
            self.complete(frame, coding);
            return Ok(());
        }
        let Some(frame) = self.begin(&picture) else {
            return Ok(());
        };
        match picture.structure {
            Structure::Frame => self.complete(frame, picture.coding),
            field => self.first_field = Some((field, frame, picture.coding)),
        }
        Ok(())
    }

    fn begin(&mut self, picture: &Picture) -> Option<Frame> {
        let is_field = picture.structure != Structure::Frame;
        let frame = Frame {
            top_field_first: if is_field {
                picture.structure == Structure::TopField
            } else {
                picture.top_field_first
            },
            repeat_first_field: picture.repeat_first_field,
            progressive: !is_field && picture.progressive_frame,
            pts: picture.pts,
        };
        if picture.coding == CodingType::Bidirectional {
            return (self.backward.is_some() && (self.forward || self.closed_group))
                .then_some(frame);
        }
        if picture.coding != CodingType::Intra && self.backward.is_none() {
            return None;
        }
        if let Some(pending) = self.backward.take() {
            self.emit(pending);
            self.forward = true;
        }
        Some(frame)
    }

    fn complete(&mut self, frame: Frame, coding: CodingType) {
        if coding == CodingType::Bidirectional {
            self.emit(frame);
        } else {
            self.backward = Some(frame);
        }
    }

    fn emit(&mut self, frame: Frame) {
        self.origin = self.origin.or(frame.pts);
        self.ready.push(frame);
    }

    fn flush(&mut self) -> Result<(), MediaError> {
        self.finish_picture()?;
        if let Some(pending) = self.backward.take() {
            self.emit(pending);
        }
        Ok(())
    }
}

struct Elementary {
    bytes: Vec<u8>,
    marks: VecDeque<(usize, i64)>,
}

fn gather(source: Arc<dyn ByteSource>) -> Result<Elementary, MediaError> {
    let mut demuxer = ProgramStream::new(source, 0);
    let mut stream = Elementary {
        bytes: Vec::new(),
        marks: VecDeque::new(),
    };
    while let Some(packet) = demuxer.next_packet()? {
        if packet.stream_id != VIDEO_STREAM {
            continue;
        }
        if let Some(pts) = packet.pts {
            stream.marks.push_back((stream.bytes.len(), pts));
        }
        stream.bytes.extend_from_slice(&packet.payload);
    }
    Ok(stream)
}

fn start_code(bytes: &[u8], from: usize) -> Option<usize> {
    let rest = bytes.get(from..)?;
    rest.windows(4)
        .position(|window| window[..3] == [0, 0, 1])
        .map(|found| from + found)
}

pub(crate) fn scan(source: Arc<dyn ByteSource>) -> Result<VideoHead, MediaError> {
    let mut stream = gather(source)?;
    let mut assembler = Assembler::default();
    let mut next = start_code(&stream.bytes, 0);
    while let Some(start) = next.filter(|_| assembler.ready.len() < WANTED_FRAMES) {
        next = start_code(&stream.bytes, start + 4);
        let code = stream.bytes[start + 3];
        let body = &stream.bytes[start + 4..next.unwrap_or(stream.bytes.len())];
        let mut pts = None;
        while code == 0 && stream.marks.front().is_some_and(|mark| mark.0 <= start) {
            pts = stream.marks.pop_front().map(|mark| mark.1);
        }
        assembler.consume(code, body, pts)?;
    }
    if assembler.ready.len() < WANTED_FRAMES {
        assembler.flush()?;
    }
    let sequence = assembler.sequence.ok_or(MediaError::Unreadable)?;
    Ok(VideoHead {
        sequence,
        frames: assembler.ready,
        origin: assembler.origin.unwrap_or(0),
    })
}
