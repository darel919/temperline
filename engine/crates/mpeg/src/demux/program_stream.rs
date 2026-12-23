// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_model::{ByteSource, MediaError};

use super::timeline::Timeline;
use super::window::Window;

pub const VIDEO_STREAM: u8 = 0xE0;
const HEADER_REACH: usize = 6 + 3 + 255;
const SCAN: usize = 1 << 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PesPacket {
    pub stream_id: u8,
    pub pts: Option<i64>,
    pub dts: Option<i64>,
    pub payload: Vec<u8>,
    pub offset: u64,
}

struct Header {
    pts: Option<i64>,
    dts: Option<i64>,
    length: usize,
}

pub struct ProgramStream {
    window: Window,
    position: u64,
    timeline: Timeline,
}

impl ProgramStream {
    pub fn new(source: Arc<dyn ByteSource>, position: u64) -> Self {
        let mut stream = Self {
            window: Window::new(source),
            position,
            timeline: Timeline::default(),
        };
        if position > 0 {
            stream.synchronise();
        }
        stream
    }

    pub fn next_packet(&mut self) -> Result<Option<PesPacket>, MediaError> {
        while let Some(start) = self.next_start_code() {
            let code = self.byte(start + 3);
            match code {
                0xBA => {
                    if let Some(clock) = self.clock_reference(start) {
                        self.timeline.advance(clock);
                    }
                    self.position = start + self.pack_header_length(start);
                }
                0xBD | 0xC0..=0xEF => {
                    if let Some(packet) = self.packet(start, code)? {
                        return Ok(Some(packet));
                    }
                }
                0xBB..=0xBF | 0xF0..=0xFF => {
                    self.position = start + 6 + self.length(start).map_or(0, u64::from);
                }
                _ => self.position = start + 4,
            }
        }
        Ok(None)
    }

    pub fn next_video_timestamp(&mut self) -> Result<Option<i64>, MediaError> {
        while let Some(packet) = self.next_packet()? {
            if packet.stream_id == VIDEO_STREAM && packet.pts.is_some() {
                return Ok(packet.pts);
            }
        }
        Ok(None)
    }

    fn synchronise(&mut self) {
        while let Some(start) = self.next_start_code() {
            if self.byte(start + 3) == 0xBA && self.is_pack_header(start) {
                self.position = start;
                return;
            }
            self.position = start + 4;
        }
        self.position = self.window.len();
    }

    fn is_pack_header(&mut self, start: u64) -> bool {
        let first = self.byte(start + 4);
        if first & 0xC4 == 0x44 {
            return self.byte(start + 6) & 0x04 != 0 && self.byte(start + 8) & 0x04 != 0;
        }
        first & 0xF1 == 0x21 && self.byte(start + 6) & 0x01 != 0
    }

    fn byte(&mut self, offset: u64) -> u8 {
        self.window.view(offset, 1).first().copied().unwrap_or(0)
    }

    fn next_start_code(&mut self) -> Option<u64> {
        let mut position = self.position;
        while position.saturating_add(4) <= self.window.len() {
            let view = self.window.view(position, SCAN);
            let (mut index, end) = (0, view.len().saturating_sub(3));
            while index < end {
                if view[index + 2] > 1 {
                    index += 3;
                } else if view[index + 2] == 1
                    && view[index] == 0
                    && view[index + 1] == 0
                    && view[index + 3] >= 0xBA
                {
                    return Some(position + index as u64);
                } else {
                    index += 1;
                }
            }
            if index == 0 {
                return None;
            }
            position += index as u64;
        }
        None
    }

    fn pack_header_length(&mut self, start: u64) -> u64 {
        if self.byte(start + 4) & 0xC0 == 0x40 {
            return 14 + u64::from(self.byte(start + 13) & 0x07);
        }
        12
    }

    fn length(&mut self, start: u64) -> Option<u16> {
        match *self.window.view(start + 4, 2) {
            [high, low] => Some(u16::from_be_bytes([high, low])),
            _ => None,
        }
    }

    fn packet(&mut self, start: u64, stream_id: u8) -> Result<Option<PesPacket>, MediaError> {
        let Some(declared) = self.length(start).filter(|&length| length > 0) else {
            self.position = start + 4;
            return Ok(None);
        };
        let whole = 6 + usize::from(declared);
        self.position = (start + whole as u64).min(self.window.len());
        let mut head = [0u8; HEADER_REACH + 16];
        let view = self.window.view(start, head.len().min(whole));
        head[..view.len()].copy_from_slice(view);
        let header = parse_header(&head)?;
        let available = self.window.view(start, whole);
        let Some(payload) = available.get(header.length..) else {
            return Ok(None);
        };
        let payload = payload.to_vec();
        Ok(Some(PesPacket {
            stream_id,
            pts: self.timeline.map(header.pts),
            dts: self.timeline.map(header.dts),
            payload,
            offset: start,
        }))
    }

    fn clock_reference(&mut self, start: u64) -> Option<i64> {
        let mut bytes = [0u8; 5];
        let view = self.window.view(start + 4, 5);
        bytes[..view.len()].copy_from_slice(view);
        if bytes[0] & 0xC0 == 0x40 {
            let at = |index: usize| i64::from(bytes[index]);
            let high = (at(0) >> 3 & 0x07) << 30 | (at(0) & 0x03) << 28;
            let middle = at(1) << 20 | (at(2) >> 3) << 15 | (at(2) & 0x03) << 13;
            let low = at(3) << 5 | at(4) >> 3;
            return Some(high | middle | low);
        }
        (bytes[0] & 0xF0 == 0x20).then(|| timestamp(&bytes, 0))
    }
}

fn at(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

fn timestamp(bytes: &[u8], index: usize) -> i64 {
    let byte = |offset: usize| i64::from(at(bytes, index + offset));
    let high = (byte(0) >> 1 & 0x07) << 30;
    let middle = byte(1) << 22 | (byte(2) >> 1) << 15;
    let low = byte(3) << 7 | byte(4) >> 1;
    high | middle | low
}

fn parse_header(bytes: &[u8]) -> Result<Header, MediaError> {
    if at(bytes, 6) & 0xC0 != 0x80 {
        return Ok(parse_legacy_header(bytes));
    }
    if at(bytes, 6) & 0x30 != 0 {
        return Err(MediaError::CopyProtected);
    }
    let flags = at(bytes, 7) >> 6;
    let extra = usize::from(at(bytes, 8));
    Ok(Header {
        pts: (flags & 2 != 0 && extra >= 5).then(|| timestamp(bytes, 9)),
        dts: (flags == 3 && extra >= 10).then(|| timestamp(bytes, 14)),
        length: 9 + extra,
    })
}

fn parse_legacy_header(bytes: &[u8]) -> Header {
    let mut index = 6;
    while at(bytes, index) == 0xFF && index - 6 < 16 {
        index += 1;
    }
    if at(bytes, index) & 0xC0 == 0x40 {
        index += 2;
    }
    let (pts, dts, size) = match at(bytes, index) & 0xF0 {
        0x20 => (Some(timestamp(bytes, index)), None, 5),
        0x30 => (
            Some(timestamp(bytes, index)),
            Some(timestamp(bytes, index + 5)),
            10,
        ),
        _ => (None, None, 1),
    };
    Header {
        pts,
        dts,
        length: index + size,
    }
}
