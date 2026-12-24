// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{EncodedSample, Raster, Rational, VideoCodec};

use super::WriteError;
use super::table::{SampleTable, Sizes};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoTrack {
    pub codec: VideoCodec,
    pub size: Raster,
    pub pal: bool,
    pub configuration: Vec<u8>,
}

pub(crate) struct VideoState {
    pub track: VideoTrack,
    pub table: SampleTable,
    pub first_decode: i64,
    pub earliest: i64,
    pub latest: i64,
    last: Option<(i64, u32)>,
}

pub(crate) struct Timing {
    decode: i64,
    presentation: i64,
    duration: u32,
    composition: i32,
}

pub(crate) fn timescale(pal: bool) -> u32 {
    if pal { 50_000 } else { 60_000 }
}

fn exact_ticks(time: Rational, scale: u32) -> Result<i64, WriteError> {
    let scaled = i128::from(time.numerator()) * i128::from(scale);
    let denominator = i128::from(time.denominator());
    if scaled % denominator != 0 {
        return Err(WriteError::Invalid("video time does not fit the timescale"));
    }
    i64::try_from(scaled / denominator).map_err(|_| WriteError::Invalid("video time out of range"))
}

impl VideoState {
    pub(crate) fn new(track: VideoTrack) -> Result<Self, WriteError> {
        let fits = |side: usize| side > 0 && u16::try_from(side).is_ok();
        if !fits(track.size.width) || !fits(track.size.height) || track.configuration.is_empty() {
            return Err(WriteError::Invalid("video track"));
        }
        let table = SampleTable::new(Sizes::Each(Vec::new()));
        Ok(Self {
            track,
            table,
            first_decode: 0,
            earliest: i64::MAX,
            latest: 0,
            last: None,
        })
    }

    pub(crate) fn timing(&self, sample: &EncodedSample) -> Result<Timing, WriteError> {
        let scale = timescale(self.track.pal);
        let decode = exact_ticks(sample.decode, scale)?;
        let presentation = exact_ticks(sample.presentation, scale)?;
        let duration = u32::try_from(exact_ticks(sample.duration, scale)?)
            .ok()
            .filter(|&ticks| ticks > 0);
        let composition = i32::try_from(presentation.saturating_sub(decode));
        let ordered = self.last.is_none_or(|(last, _)| {
            decode > last && u32::try_from(decode.saturating_sub(last)).is_ok()
        });
        match (duration, composition) {
            (Some(duration), Ok(composition)) if ordered => Ok(Timing {
                decode,
                presentation,
                duration,
                composition,
            }),
            _ => Err(WriteError::Invalid("video sample timing")),
        }
    }

    pub(crate) fn record(
        &mut self,
        timing: Timing,
        size: u32,
        keyframe: bool,
        offset: u64,
        extends_chunk: bool,
    ) {
        match self.last {
            Some((last, _)) => self
                .table
                .durations
                .push(1, u32::try_from(timing.decode - last).unwrap_or(u32::MAX)),
            None => self.first_decode = timing.decode,
        }
        self.last = Some((timing.decode, timing.duration));
        self.earliest = self.earliest.min(timing.presentation);
        self.latest = self.latest.max(
            timing
                .presentation
                .saturating_add(i64::from(timing.duration)),
        );
        self.table.composition.push(1, timing.composition);
        if let Sizes::Each(sizes) = &mut self.table.sizes {
            sizes.push(size);
        }
        if keyframe {
            self.table.sync.push(self.table.sizes.count());
        }
        self.table.place(offset, 1, extends_chunk);
    }

    pub(crate) fn close(&mut self) -> Result<(), WriteError> {
        let Some((_, duration)) = self.last else {
            return Err(WriteError::Invalid("no video samples"));
        };
        self.table.durations.push(1, duration);
        Ok(())
    }
}
