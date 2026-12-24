// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use js_sys::{Array, Uint8Array};
use temperline_model::{
    EncodeConfig, EncodeError, EncodedSample, Encoder, EncoderInfo, OutputFrame, Rational,
    VideoCodec,
};
use wasm_bindgen::{JsCast, JsValue};

use crate::bridge::{JsChunk, JsEncoder};

const MICROSECONDS: f64 = 1_000_000.0;

pub(crate) struct WebEncoder {
    bridge: JsEncoder,
    codec: VideoCodec,
    ten_bit_input: bool,
    frame_rate: Rational,
    decoded: i64,
    eight_bit_frames: Arc<AtomicBool>,
}

impl WebEncoder {
    pub fn new(bridge: JsEncoder, eight_bit_frames: Arc<AtomicBool>) -> Self {
        Self {
            bridge,
            codec: VideoCodec::Hevc,
            ten_bit_input: false,
            frame_rate: Rational::integer(1),
            decoded: 0,
            eight_bit_frames,
        }
    }

    fn period(&self) -> Rational {
        Rational::new(self.frame_rate.denominator(), self.frame_rate.numerator())
    }

    fn samples(&mut self, chunks: Array) -> Vec<EncodedSample> {
        chunks
            .iter()
            .map(|value| self.sample(value.unchecked_into()))
            .collect()
    }

    fn sample(&mut self, chunk: JsChunk) -> EncodedSample {
        let period = self.period();
        let index = (chunk.timestamp() * self.frame_rate.seconds() / MICROSECONDS).round() as i64;
        let decode = period * Rational::integer(self.decoded);
        self.decoded += 1;
        EncodedSample {
            data: chunk.data().to_vec(),
            presentation: period * Rational::integer(index),
            decode,
            duration: period,
            keyframe: chunk.keyframe(),
        }
    }
}

fn thrown(error: JsValue) -> EncodeError {
    let message = js_sys::Error::from(error).message();
    EncodeError(String::from(message))
}

impl Encoder for WebEncoder {
    fn configure(&mut self, config: &EncodeConfig) -> Result<EncoderInfo, EncodeError> {
        self.codec = config.codec;
        self.ten_bit_input = config.ten_bit;
        self.frame_rate = config.frame_rate;
        let chosen = self
            .bridge
            .configure(
                config.size.width as u32,
                config.size.height as u32,
                config.ten_bit,
                config.frame_rate.seconds(),
                config.pal,
            )
            .map_err(thrown)?;
        self.codec = if chosen == "h264" {
            VideoCodec::H264
        } else {
            VideoCodec::Hevc
        };
        let narrowed = config.ten_bit && chosen != "hevc10";
        self.eight_bit_frames.store(narrowed, Ordering::Release);
        Ok(EncoderInfo {
            hardware: false,
            codec: self.codec,
            ten_bit: chosen == "hevc10",
        })
    }

    fn encode(&mut self, frame: &OutputFrame) -> Result<Vec<EncodedSample>, EncodeError> {
        let timestamp = (frame.time.seconds() * MICROSECONDS).round();
        let luma = Uint8Array::from(frame.luma.as_slice());
        let chroma = Uint8Array::from(frame.chroma.as_slice());
        let chunks = self
            .bridge
            .encode(luma, chroma, timestamp)
            .map_err(thrown)?;
        Ok(self.samples(chunks))
    }

    fn finish(&mut self) -> Result<Vec<EncodedSample>, EncodeError> {
        let chunks = self.bridge.finish().map_err(thrown)?;
        Ok(self.samples(chunks))
    }

    fn codec_configuration(&self) -> Option<Vec<u8>> {
        self.bridge.description()
    }
}
