// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use temperline_model::{
    AudioCodec, AudioInfo, AudioPacket, ByteSource, EncodedSample, Raster, Rational, VideoCodec,
};
use temperline_mp4::{AudioTrack, Expectation, MovieWriter, Sink, VideoTrack, verify};

const SAMPLE_BYTES: usize = 64 << 20;
const SAMPLES: i64 = 70;

#[derive(Default)]
struct Sparse {
    kept: BTreeMap<u64, Vec<u8>>,
    length: u64,
}

impl Sink for Sparse {
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> std::io::Result<()> {
        if bytes.iter().any(|&byte| byte != 0) {
            self.kept.insert(offset, bytes.to_vec());
        }
        self.length = self.length.max(offset + bytes.len() as u64);
        Ok(())
    }
}

impl ByteSource for Sparse {
    fn len(&self) -> u64 {
        self.length
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        let count = buffer
            .len()
            .min(usize::try_from(self.length.saturating_sub(offset)).unwrap_or(usize::MAX));
        buffer[..count].fill(0);
        for (&start, bytes) in &self.kept {
            for (at, &byte) in (start..).zip(bytes) {
                if let Some(slot) = at
                    .checked_sub(offset)
                    .and_then(|index| buffer[..count].get_mut(index as usize))
                {
                    *slot = byte;
                }
            }
        }
        count
    }
}

#[test]
fn movies_over_four_gibibytes_use_wide_offsets() {
    let size = Raster::new(720, 576);
    let track = VideoTrack {
        codec: VideoCodec::Hevc,
        size,
        pal: true,
        configuration: vec![1; 23],
    };
    let mut writer = MovieWriter::new(Sparse::default(), track, None, None).unwrap();
    let sample = vec![0; SAMPLE_BYTES];
    for index in 0..SAMPLES {
        let time = Rational::new(index, 50);
        let duration = Rational::new(1, 50);
        let data = sample.clone();
        writer
            .add_video(EncodedSample {
                data,
                presentation: time,
                decode: time,
                duration,
                keyframe: true,
            })
            .unwrap();
    }
    let movie = writer.finish().unwrap();
    assert!(movie.length > u64::from(u32::MAX));
    assert!(
        movie
            .kept
            .values()
            .any(|bytes| bytes.windows(4).any(|window| window == b"co64"))
    );
    let expectation = Expectation {
        frames: SAMPLES as u64,
        duration: Rational::new(SAMPLES, 50),
        size,
        codec: VideoCodec::Hevc,
        pal: true,
        audio_channels: None,
    };
    verify(&movie, &expectation).unwrap();
}

#[test]
fn long_pcm_recordings_pass_verification() {
    const SECONDS: i64 = 1_400;
    let size = Raster::new(720, 576);
    let track = VideoTrack {
        codec: VideoCodec::Hevc,
        size,
        pal: true,
        configuration: vec![1; 23],
    };
    let info = AudioInfo {
        codec: AudioCodec::Lpcm,
        sample_rate: 48_000,
        channels: 1,
        bits_per_sample: 16,
    };
    let second = vec![0; 96_000];
    let sound = AudioTrack {
        info,
        first_packet: second.clone(),
    };
    let mut writer = MovieWriter::new(Sparse::default(), track, Some(sound), None).unwrap();
    writer
        .add_video(EncodedSample {
            data: vec![1; 8],
            presentation: Rational::ZERO,
            decode: Rational::ZERO,
            duration: Rational::integer(SECONDS),
            keyframe: true,
        })
        .unwrap();
    for index in 0..SECONDS {
        writer
            .add_audio(AudioPacket {
                data: second.clone(),
                time: Rational::integer(index),
                duration: Rational::integer(1),
                info,
            })
            .unwrap();
    }
    let movie = writer.finish().unwrap();
    let expectation = Expectation {
        frames: 1,
        duration: Rational::integer(SECONDS),
        size,
        codec: VideoCodec::Hevc,
        pal: true,
        audio_channels: Some(1),
    };
    verify(&movie, &expectation).unwrap();
}
