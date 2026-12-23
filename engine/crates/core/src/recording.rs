// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_model::{ByteSource, ClipInfo, FrameSource, MediaError, Rational};
use temperline_mp4::probe;
use temperline_mpeg::demux::TICKS_PER_SECOND;
use temperline_mpeg::video::VideoReader;

use crate::CoreError;

const SEEK_LEAD_SECONDS: f64 = 1.5;

pub(crate) struct Part {
    pub source: Arc<dyn ByteSource>,
    pub duration: Rational,
    pub offset: Rational,
    pub origin: i64,
}

impl Part {
    pub(crate) fn position(&self, time: Rational) -> u64 {
        let total = self.duration.seconds();
        if total <= 0.0 {
            return 0;
        }
        let fraction =
            (((time - self.offset).seconds() - SEEK_LEAD_SECONDS) / total).clamp(0.0, 1.0);
        (self.source.len() as f64 * fraction) as u64
    }
}

#[derive(Clone)]
pub struct Recording {
    pub(crate) parts: Arc<[Part]>,
    info: ClipInfo,
}

impl Recording {
    pub fn open(sources: Vec<Arc<dyn ByteSource>>) -> Result<Self, CoreError> {
        let mut parts = Vec::with_capacity(sources.len());
        let mut head: Option<ClipInfo> = None;
        let mut total = Rational::ZERO;
        for source in sources {
            let info = probe(source.clone())?;
            if let Some(head) = &mut head {
                if (head.raster, head.frame_rate, head.audio)
                    != (info.raster, info.frame_rate, info.audio)
                {
                    return Err(CoreError::MismatchedParts);
                }
                head.uses_repeat_first_field |= info.uses_repeat_first_field;
            }
            let origin = origin_of(&source)?;
            parts.push(Part {
                source,
                duration: info.duration,
                offset: total,
                origin,
            });
            total = total + info.duration;
            head.get_or_insert(info);
        }
        let mut info = head.ok_or(MediaError::Unreadable)?;
        info.duration = total;
        Ok(Self {
            parts: parts.into(),
            info,
        })
    }

    pub fn info(&self) -> &ClipInfo {
        &self.info
    }

    pub(crate) fn part_at(&self, time: Rational) -> usize {
        self.parts
            .iter()
            .rposition(|part| part.offset <= time)
            .unwrap_or(0)
    }
}

fn origin_of(source: &Arc<dyn ByteSource>) -> Result<i64, MediaError> {
    let mut reader = VideoReader::starting_at(source.clone(), 0, Some(0))?;
    let first = reader.next_frame()?.ok_or(MediaError::Unreadable)?;
    Ok((first.presentation_time * Rational::integer(TICKS_PER_SECOND)).floor())
}
