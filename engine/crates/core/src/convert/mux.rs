// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{
    EncodeConfig, EncodeError, EncodedSample, Encoder, EncoderInfo, OutputFrame, Rational,
};
use temperline_mp4::{Expectation, MovieWriter, Sink, VideoTrack};

use super::audio::AudioFeed;
use super::plan::Plan;
use super::{Conversion, timed};
use crate::CoreError;
use crate::checkpoint::Chunk;

struct Chunking {
    frames: i64,
    start_index: i64,
    number: u32,
    samples: Vec<EncodedSample>,
    decode_shift: Option<Rational>,
    written: i64,
    complete: bool,
}

pub(crate) struct Muxer<E, S: Sink> {
    encoder: E,
    request: EncodeConfig,
    chunking: Option<Chunking>,
    configuration: Option<Vec<u8>>,
    last_time: Rational,
    pub damaged: bool,
    info: EncoderInfo,
    sink: Option<S>,
    writer: Option<MovieWriter<S>>,
    audio: AudioFeed,
    audio_channels: Option<u16>,
    recorded: Option<i64>,
    expectation: Expectation,
    start: Rational,
    period: Rational,
    next_index: i64,
    pub encode_seconds: f64,
    pub mux_seconds: f64,
}

impl<E: Encoder, S: Sink> Muxer<E, S> {
    pub(crate) fn new(
        request: &Conversion<'_>,
        plan: &Plan,
        mut encoder: E,
        sink: S,
        chunk_seconds: Option<u32>,
    ) -> Result<Self, CoreError> {
        let size = plan.configuration.output;
        let pal = plan.configuration.source.is_pal();
        let config = EncodeConfig {
            size,
            codec: request.output.codec,
            ten_bit: plan.configuration.ten_bit,
            frame_rate: Rational::new(
                plan.output_period.denominator(),
                plan.output_period.numerator(),
            ),
            pal,
            quality: request.output.quality(),
        };
        let info = encoder.configure(&config)?;
        let chunking = chunk_seconds.map(|seconds| {
            let rate = Rational::new(
                plan.output_period.denominator(),
                plan.output_period.numerator(),
            );
            Chunking {
                frames: (Rational::integer(i64::from(seconds)) * rate + Rational::new(1, 2))
                    .floor()
                    .max(1),
                start_index: 0,
                number: 0,
                samples: Vec::new(),
                decode_shift: None,
                written: 0,
                complete: false,
            }
        });
        let audio = AudioFeed::new(request.recording, plan.start, plan.audio_limit)?;
        let audio_channels = audio.track().map(|track| track.info.channels);
        let codec = info.codec;
        let expectation = Expectation {
            frames: 0,
            duration: Rational::ZERO,
            size,
            codec,
            pal,
            audio_channels,
        };
        Ok(Self {
            encoder,
            request: config,
            chunking,
            configuration: None,
            last_time: Rational::ZERO,
            damaged: false,
            info,
            sink: Some(sink),
            writer: None,
            audio,
            audio_channels,
            recorded: request.recorded_at_unix_seconds,
            expectation,
            start: plan.start,
            period: plan.output_period,
            next_index: 0,
            encode_seconds: 0.0,
            mux_seconds: 0.0,
        })
    }

    pub(crate) fn frames(&self) -> u64 {
        self.expectation.frames
    }

    pub(crate) fn is_chunked(&self) -> bool {
        self.chunking.is_some()
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.chunking
            .as_ref()
            .is_some_and(|chunking| chunking.complete)
    }

    fn index_of(&self, time: Rational) -> i64 {
        let rate = Rational::new(self.period.denominator(), self.period.numerator());
        let position = (time - self.start) * rate + Rational::new(1, 2);
        position.floor().max(self.next_index)
    }

    pub(crate) fn is_chunk_due(&self, frame: &OutputFrame) -> bool {
        self.chunking.as_ref().is_some_and(|chunking| {
            self.index_of(frame.time) - chunking.start_index >= chunking.frames
        })
    }

    pub(crate) fn push(&mut self, frame: &mut OutputFrame) -> Result<(), CoreError> {
        let index = self.index_of(frame.time);
        self.next_index = index + 1;
        self.last_time = frame.time;
        frame.time = self.period * Rational::integer(index);
        self.expectation.frames += 1;
        self.expectation.duration = self.period * Rational::integer(self.next_index);
        let samples = timed(&mut self.encode_seconds, || self.encoder.encode(frame))?;
        self.record(samples)
    }

    fn record(&mut self, mut samples: Vec<EncodedSample>) -> Result<(), CoreError> {
        if let Some(chunking) = &mut self.chunking {
            let base = self.period * Rational::integer(chunking.written);
            for sample in &mut samples {
                let shift = *chunking.decode_shift.get_or_insert(base - sample.decode);
                sample.decode = sample.decode + shift;
            }
            chunking.written += samples.len() as i64;
            chunking.samples.extend_from_slice(&samples);
        }
        self.write(samples)
    }

    pub(crate) fn close_chunk(
        &mut self,
        last: bool,
        damaged: bool,
    ) -> Result<(u32, Chunk), CoreError> {
        let samples = timed(&mut self.encode_seconds, || self.encoder.finish())?;
        self.record(samples)?;
        let configuration = self.codec_configuration()?;
        self.configuration = Some(configuration.clone());
        self.damaged |= damaged;
        let chunking = self.chunking.as_mut().ok_or(CoreError::Pipeline)?;
        let chunk = Chunk {
            last,
            damaged: self.damaged,
            codec: self.info.codec,
            ten_bit: self.info.ten_bit,
            next_index: self.next_index,
            frames: self.expectation.frames,
            resume_after: self.last_time,
            configuration,
            samples: std::mem::take(&mut chunking.samples),
        };
        let number = chunking.number;
        chunking.number += 1;
        chunking.start_index = self.next_index;
        chunking.decode_shift = None;
        chunking.complete = last;
        Ok((number, chunk))
    }

    fn codec_configuration(&self) -> Result<Vec<u8>, CoreError> {
        let current = self.encoder.codec_configuration();
        match (&self.configuration, current) {
            (Some(stored), Some(current)) if *stored != current => {
                Err(CoreError::CheckpointMismatch)
            }
            (Some(stored), _) => Ok(stored.clone()),
            (None, Some(current)) => Ok(current),
            (None, None) => Err(EncodeError("no codec configuration".into()).into()),
        }
    }

    pub(crate) fn reopen(&mut self) -> Result<(), CoreError> {
        let info = self.encoder.configure(&self.request)?;
        if (info.codec, info.ten_bit) != (self.info.codec, self.info.ten_bit) {
            return Err(CoreError::CheckpointMismatch);
        }
        Ok(())
    }

    pub(crate) fn restore(&mut self, chunk: Chunk) -> Result<(), CoreError> {
        if (chunk.codec, chunk.ten_bit) != (self.info.codec, self.info.ten_bit) {
            return Err(CoreError::CheckpointMismatch);
        }
        let chunking = self.chunking.as_mut().ok_or(CoreError::Pipeline)?;
        chunking.written += chunk.samples.len() as i64;
        chunking.number += 1;
        chunking.start_index = chunk.next_index;
        chunking.complete = chunk.last;
        self.next_index = chunk.next_index;
        self.last_time = chunk.resume_after;
        self.damaged |= chunk.damaged;
        self.expectation.frames = chunk.frames;
        self.expectation.duration = self.period * Rational::integer(chunk.next_index);
        self.configuration = Some(chunk.configuration);
        self.write(chunk.samples)
    }

    fn write(&mut self, samples: Vec<EncodedSample>) -> Result<(), CoreError> {
        if samples.is_empty() {
            return Ok(());
        }
        let start = super::now();
        if self.writer.is_none() {
            self.writer = Some(self.open()?);
        }
        let writer = self.writer.as_mut().ok_or(CoreError::Pipeline)?;
        for sample in samples {
            let until = sample.presentation + Rational::integer(1);
            writer.add_video(sample)?;
            self.audio.feed(writer, Some(until))?;
        }
        self.mux_seconds += super::now() - start;
        Ok(())
    }

    fn open(&mut self) -> Result<MovieWriter<S>, CoreError> {
        let configuration = match &self.configuration {
            Some(stored) => stored.clone(),
            None => self.codec_configuration()?,
        };
        let video = VideoTrack {
            codec: self.expectation.codec,
            size: self.expectation.size,
            pal: self.expectation.pal,
            configuration,
        };
        let sink = self.sink.take().ok_or(CoreError::Pipeline)?;
        Ok(MovieWriter::new(
            sink,
            video,
            self.audio.track(),
            self.recorded,
        )?)
    }

    pub(crate) fn drain(&mut self) -> Result<(), CoreError> {
        let samples = timed(&mut self.encode_seconds, || self.encoder.finish())?;
        self.write(samples)?;
        self.drain_audio()
    }

    pub(crate) fn drain_audio(&mut self) -> Result<(), CoreError> {
        let start = super::now();
        if let Some(writer) = self.writer.as_mut() {
            self.audio.feed(writer, None)?;
        }
        self.mux_seconds += super::now() - start;
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<(S, Expectation, EncoderInfo), CoreError> {
        let mut writer = self.writer.ok_or(CoreError::NoFrames)?;
        writer.end_audio_at(self.expectation.duration);
        let sink = writer.finish()?;
        let expectation = Expectation {
            audio_channels: self.audio_channels,
            ..self.expectation
        };
        Ok((sink, expectation, self.info))
    }
}
