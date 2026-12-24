// SPDX-License-Identifier: AGPL-3.0-only

mod headers;
mod pictures;

use std::sync::Arc;

use temperline_model::{ByteSource, ClipInfo, MediaError, Rational, ScanSource, ScanType};
use temperline_mpeg::demux::{ProgramStream, TICKS_PER_SECOND, VIDEO_STREAM};

use crate::audio::AudioReader;

const PROBE_BYTES: u64 = 6 << 20;

struct Prefix {
    source: Arc<dyn ByteSource>,
    length: u64,
}

impl ByteSource for Prefix {
    fn len(&self) -> u64 {
        self.length
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        let available = usize::try_from(self.length.saturating_sub(offset)).unwrap_or(usize::MAX);
        let count = buffer.len().min(available);
        self.source.read_at(offset, &mut buffer[..count])
    }
}

fn head(source: &Arc<dyn ByteSource>) -> Arc<dyn ByteSource> {
    let length = source.len().min(PROBE_BYTES);
    Arc::new(Prefix {
        source: source.clone(),
        length,
    })
}

pub(crate) fn origin(source: &Arc<dyn ByteSource>) -> Result<i64, MediaError> {
    Ok(pictures::scan(head(source))?.origin)
}

pub fn probe(source: Arc<dyn ByteSource>) -> Result<ClipInfo, MediaError> {
    let video = pictures::scan(head(&source))?;
    let first = video.frames.first().ok_or(MediaError::Unreadable)?;
    let rate = video.sequence.frame_rate().ok_or(MediaError::Unreadable)?;
    let progressive =
        video.sequence.progressive && video.frames.iter().all(|frame| frame.progressive);
    let scan = match (progressive, first.top_field_first) {
        (true, _) => ScanType::Progressive,
        (false, true) => ScanType::TopFirst,
        (false, false) => ScanType::BottomFirst,
    };
    let duration = duration(&source, video.origin, rate)?;
    let audio = AudioReader::with_origin(head(&source), video.origin)
        .next_packet()?
        .map(|packet| packet.info);
    Ok(ClipInfo {
        raster: video.sequence.raster(),
        frame_rate: rate,
        shape: video.sequence.shape(),
        scan,
        scan_source: ScanSource::Stream,
        duration,
        audio,
        uses_repeat_first_field: video.frames.iter().any(|frame| frame.repeat_first_field),
    })
}

fn duration(
    source: &Arc<dyn ByteSource>,
    origin: i64,
    rate: Rational,
) -> Result<Rational, MediaError> {
    let frame_ticks = (TICKS_PER_SECOND * rate.denominator() / rate.numerator()).max(1);
    let ticks = last_timestamp(source, origin)?
        .saturating_sub(origin)
        .max(0)
        .saturating_add(frame_ticks);
    let count = ticks.saturating_add(frame_ticks / 2) / frame_ticks;
    Ok(Rational::integer(count) * Rational::new(rate.denominator(), rate.numerator()))
}

fn last_timestamp(source: &Arc<dyn ByteSource>, origin: i64) -> Result<i64, MediaError> {
    let tail = source.len().saturating_sub(PROBE_BYTES);
    let last = latest_from(source, tail)?;
    if tail > 0 && (last <= origin || clock_restarts(source)) {
        return latest_from(source, 0);
    }
    Ok(last)
}

fn clock_restarts(source: &Arc<dyn ByteSource>) -> bool {
    let first = ProgramStream::new(source.clone(), 0).next_video_timestamp();
    let middle = ProgramStream::new(source.clone(), source.len() / 2).next_video_timestamp();
    matches!((first, middle), (Ok(Some(first)), Ok(Some(middle))) if middle < first)
}

fn latest_from(source: &Arc<dyn ByteSource>, position: u64) -> Result<i64, MediaError> {
    let mut demuxer = ProgramStream::new(source.clone(), position);
    let mut last = 0;
    while let Some(packet) = demuxer.next_packet()? {
        if packet.stream_id == VIDEO_STREAM {
            last = packet.pts.map_or(last, |pts| last.max(pts));
        }
    }
    Ok(last)
}
