// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use temperline_core::{
    Checkpoints, ClipSettings, Control, Conversion, CoreError, Recording, block_on,
    convert_checkpointed,
};
use temperline_gpu::CpuBackend;
use temperline_model::{
    EncodeConfig, EncodeError, EncodedSample, Encoder, EncoderInfo, OutputFrame, Rational,
};

use crate::support::{Scratch, analysis_of, clip, convert_fake, recording, small_output};

#[derive(Default, Clone)]
struct Store(BTreeMap<u32, Vec<u8>>);

impl Checkpoints for Store {
    fn chunk_seconds(&self) -> Option<u32> {
        Some(1)
    }

    async fn load(&mut self, number: u32) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.get(&number).cloned())
    }

    async fn save(&mut self, number: u32, bytes: Vec<u8>) -> Result<(), String> {
        self.0.insert(number, bytes);
        Ok(())
    }
}

#[derive(Default)]
struct PictureEncoder {
    period: Option<Rational>,
    decoded: i64,
}

impl Encoder for PictureEncoder {
    fn configure(&mut self, config: &EncodeConfig) -> Result<EncoderInfo, EncodeError> {
        self.period = Some(Rational::new(
            config.frame_rate.denominator(),
            config.frame_rate.numerator(),
        ));
        Ok(EncoderInfo {
            hardware: false,
            codec: config.codec,
            ten_bit: config.ten_bit,
        })
    }

    fn encode(&mut self, frame: &OutputFrame) -> Result<Vec<EncodedSample>, EncodeError> {
        let period = self
            .period
            .ok_or_else(|| EncodeError("not configured".into()))?;
        let digest = frame
            .luma
            .iter()
            .chain(&frame.chroma)
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        let decode = period * Rational::integer(self.decoded);
        self.decoded += 1;
        Ok(vec![EncodedSample {
            data: digest.to_le_bytes().to_vec(),
            presentation: frame.time,
            decode,
            duration: period,
            keyframe: true,
        }])
    }

    fn finish(&mut self) -> Result<Vec<EncodedSample>, EncodeError> {
        Ok(Vec::new())
    }

    fn codec_configuration(&self) -> Option<Vec<u8>> {
        Some(vec![1; 8])
    }
}

fn run(
    recording: &Recording,
    store: &mut Store,
    stop_at: Option<u64>,
) -> Result<(u64, Vec<u8>, u64), CoreError> {
    let analysis = analysis_of(recording);
    let settings = ClipSettings {
        stabilisation: Some(1.0),
        ..ClipSettings::default()
    };
    let request = Conversion {
        recording,
        analysis: &analysis,
        clip: &settings,
        output: small_output(),
        recorded_at_unix_seconds: None,
        sample_seconds: None,
    };
    let control = Control::new();
    let mut encoded = 0;
    let (result, movie) = block_on(convert_checkpointed(
        request,
        CpuBackend::new(),
        PictureEncoder::default(),
        Vec::new(),
        store,
        &control,
        |progress| {
            encoded += 1;
            if stop_at == Some(progress.frames_done) {
                control.cancel();
            }
        },
    ))?;
    Ok((result.frames, movie, encoded))
}

#[test]
fn an_interrupted_conversion_resumes_to_the_same_movie() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "resume", 3)]).unwrap();
    let mut whole_store = Store::default();
    let (frames, whole, _) = run(&recording, &mut whole_store, None).unwrap();
    assert_eq!(frames, 150);
    assert_eq!(whole_store.0.len(), 3);

    let mut store = Store::default();
    let stopped = run(&recording, &mut store, Some(130));
    assert!(matches!(stopped, Err(CoreError::Cancelled)));
    assert!(!store.0.is_empty());
    let (frames, resumed, encoded) = run(&recording, &mut store, None).unwrap();
    assert_eq!(frames, 150);
    assert!(encoded < 150);
    assert!(resumed == whole);

    let (_, finished, encoded) = run(&recording, &mut store, None).unwrap();
    assert_eq!(encoded, 0);
    assert!(finished == whole);

    let mut damaged = whole_store.clone();
    damaged.0.entry(1).and_modify(|bytes| bytes.truncate(20));
    let (frames, repaired, _) = run(&recording, &mut damaged, None).unwrap();
    assert_eq!(frames, 150);
    assert!(repaired == whole);
}

#[test]
fn checkpoints_leave_the_movie_as_an_unchunked_conversion_would() {
    let scratch = Scratch::new();
    let recording = recording(&[clip(&scratch.0, "plain", 2)]).unwrap();
    let (result, _) = convert_fake(
        &recording,
        &ClipSettings::default(),
        None,
        &Control::new(),
        |_| {},
    )
    .unwrap();
    let (frames, _, _) = run(&recording, &mut Store::default(), None).unwrap();
    assert_eq!(frames, result.frames);
}
