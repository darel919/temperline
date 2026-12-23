// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;

use temperline_model::{EncodedSample, Rational, VideoCodec};

const MAGIC: &[u8; 4] = b"TLC1";

pub trait Checkpoints {
    fn chunk_seconds(&self) -> Option<u32>;

    fn load(&mut self, number: u32) -> impl Future<Output = Result<Option<Vec<u8>>, String>>;

    fn save(&mut self, number: u32, bytes: Vec<u8>) -> impl Future<Output = Result<(), String>>;
}

pub struct NoCheckpoints;

impl Checkpoints for NoCheckpoints {
    fn chunk_seconds(&self) -> Option<u32> {
        None
    }

    async fn load(&mut self, _: u32) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    async fn save(&mut self, _: u32, _: Vec<u8>) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chunk {
    pub last: bool,
    pub damaged: bool,
    pub codec: VideoCodec,
    pub ten_bit: bool,
    pub next_index: i64,
    pub frames: u64,
    pub resume_after: Rational,
    pub configuration: Vec<u8>,
    pub samples: Vec<EncodedSample>,
}

impl Chunk {
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend([
            u8::from(self.last),
            u8::from(self.damaged),
            u8::from(self.codec == VideoCodec::Hevc),
            u8::from(self.ten_bit),
        ]);
        bytes.extend(self.next_index.to_le_bytes());
        bytes.extend(self.frames.to_le_bytes());
        put_time(&mut bytes, self.resume_after);
        put_slice(&mut bytes, &self.configuration);
        bytes.extend((self.samples.len() as u32).to_le_bytes());
        for sample in &self.samples {
            put_time(&mut bytes, sample.presentation);
            put_time(&mut bytes, sample.decode);
            put_time(&mut bytes, sample.duration);
            bytes.push(u8::from(sample.keyframe));
            put_slice(&mut bytes, &sample.data);
        }
        bytes
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        if reader.take(MAGIC.len())? != MAGIC {
            return None;
        }
        let [last, damaged, hevc, ten_bit] = reader.array()?;
        let next_index = i64::from_le_bytes(reader.array()?);
        let frames = u64::from_le_bytes(reader.array()?);
        let resume_after = reader.time()?;
        let configuration = reader.slice()?.to_vec();
        let count = u32::from_le_bytes(reader.array()?);
        let mut samples = Vec::new();
        for _ in 0..count {
            samples.push(EncodedSample {
                presentation: reader.time()?,
                decode: reader.time()?,
                duration: reader.time()?,
                keyframe: reader.array::<1>()? == [1],
                data: reader.slice()?.to_vec(),
            });
        }
        reader.0.is_empty().then_some(Self {
            last: last == 1,
            damaged: damaged == 1,
            codec: if hevc == 1 {
                VideoCodec::Hevc
            } else {
                VideoCodec::H264
            },
            ten_bit: ten_bit == 1,
            next_index,
            frames,
            resume_after,
            configuration,
            samples,
        })
    }
}

fn put_time(bytes: &mut Vec<u8>, time: Rational) {
    bytes.extend(time.numerator().to_le_bytes());
    bytes.extend(time.denominator().to_le_bytes());
}

fn put_slice(bytes: &mut Vec<u8>, slice: &[u8]) {
    bytes.extend((slice.len() as u32).to_le_bytes());
    bytes.extend_from_slice(slice);
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(length)?;
        self.0 = tail;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn slice(&mut self) -> Option<&'a [u8]> {
        let length = u32::from_le_bytes(self.array()?);
        self.take(length as usize)
    }

    fn time(&mut self) -> Option<Rational> {
        let numerator = i64::from_le_bytes(self.array()?);
        let denominator = i64::from_le_bytes(self.array()?);
        (denominator > 0).then(|| Rational::new(numerator, denominator))
    }
}
