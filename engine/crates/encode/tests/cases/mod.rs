// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Instant;

use temperline_encode::{H264_QUALITY, HEVC_QUALITY, VideoToolboxEncoder};
use temperline_model::{
    EncodeConfig, EncodedSample, Encoder, OutputFrame, Raster, Rational, VideoCodec,
};

const FRAMES: usize = 60;
const SIZES: [Raster; 2] = [Raster::new(1280, 720), Raster::new(960, 720)];

fn config(size: Raster, codec: VideoCodec, ten_bit: bool, pal: bool) -> EncodeConfig {
    let frame_rate = if pal {
        Rational::integer(50)
    } else {
        Rational::new(60000, 1001)
    };
    let quality = if codec == VideoCodec::Hevc {
        HEVC_QUALITY
    } else {
        H264_QUALITY
    };
    EncodeConfig {
        size,
        codec,
        ten_bit,
        frame_rate,
        pal,
        quality,
    }
}

fn frames(config: &EncodeConfig, count: usize) -> Vec<OutputFrame> {
    let rate = config.frame_rate;
    (0..count)
        .map(|index| {
            let time = Rational::new(index as i64 * rate.denominator(), rate.numerator());
            crate::support::frame(config.size, config.ten_bit, index, time)
        })
        .collect()
}

fn check_timing(config: &EncodeConfig, samples: &[EncodedSample]) {
    let duration = Rational::new(
        config.frame_rate.denominator(),
        config.frame_rate.numerator(),
    );
    assert_eq!(samples.len(), FRAMES);
    assert!(samples[0].keyframe);
    assert!(
        samples
            .windows(2)
            .all(|pair| pair[0].decode < pair[1].decode)
    );
    assert!(samples.iter().all(|sample| sample.duration == duration));
    let mut times: Vec<_> = samples.iter().map(|sample| sample.presentation).collect();
    times.sort();
    let expected: Vec<_> = frames(config, FRAMES)
        .iter()
        .map(|frame| frame.time)
        .collect();
    assert_eq!(times, expected);
    let mut keys: Vec<_> = samples
        .iter()
        .filter(|sample| sample.keyframe)
        .map(|sample| sample.presentation)
        .collect();
    keys.sort();
    keys.push(times[FRAMES - 1] + duration);
    assert!(
        keys.windows(2)
            .all(|pair| pair[1] - pair[0] <= Rational::new(1, 2)),
        "{keys:?}"
    );
}

fn round_trip(codec: VideoCodec, ten_bit: bool) {
    for (size, pal) in SIZES.into_iter().zip([true, false]) {
        let config = config(size, codec, ten_bit, pal);
        let input = frames(&config, FRAMES);
        let mut encoder = VideoToolboxEncoder::new();
        let info = encoder.configure(&config).expect("configure");
        assert!(info.hardware);
        let start = Instant::now();
        let mut samples = Vec::new();
        for frame in &input {
            samples.extend(encoder.encode(frame).expect("encode"));
        }
        samples.extend(encoder.finish().expect("finish"));
        let rate = FRAMES as f64 / start.elapsed().as_secs_f64();
        check_timing(&config, &samples);
        let record = encoder.codec_configuration().expect("configuration");
        assert_eq!(record[0], 1);
        let name = format!("{codec:?}-{ten_bit}-{}", size.width);
        let decoded = crate::support::decode(&name, codec, &record, &samples);
        let psnr = crate::support::luma_psnr(&decoded.pictures, size, ten_bit, FRAMES);
        let bytes: usize = samples.iter().map(|sample| sample.data.len()).sum();
        eprintln!("{name}: {rate:.0} fps, {psnr:.2} dB, {bytes} bytes");
        assert!(psnr >= 35.0, "{psnr}");
        let primaries = if pal { "bt470bg" } else { "smpte170m" };
        for tag in [
            "color_range=tv".to_owned(),
            "color_space=smpte170m".to_owned(),
            "color_transfer=bt709".to_owned(),
            format!("color_primaries={primaries}"),
        ] {
            assert!(
                decoded.tags.contains(&tag),
                "{tag} missing in {}",
                decoded.tags
            );
        }
    }
}

#[test]
fn hevc_ten_bit() {
    round_trip(VideoCodec::Hevc, true);
}

#[test]
fn hevc_eight_bit() {
    round_trip(VideoCodec::Hevc, false);
}

#[test]
fn h264() {
    round_trip(VideoCodec::H264, false);
}

#[test]
fn rejects_bad_input() {
    let good = config(Raster::new(320, 240), VideoCodec::Hevc, false, true);
    let mut encoder = VideoToolboxEncoder::new();
    let frame = frames(&good, 1).remove(0);
    assert!(encoder.encode(&frame).is_err());
    assert!(encoder.finish().is_err());
    let ten_bit_h264 = config(good.size, VideoCodec::H264, true, true);
    assert!(encoder.configure(&ten_bit_h264).is_err());
    let odd = config(Raster::new(321, 240), VideoCodec::Hevc, false, true);
    assert!(encoder.configure(&odd).is_err());
    encoder.configure(&good).expect("configure");
    let mut short = frame.clone();
    short.chroma.pop();
    assert!(encoder.encode(&short).is_err());
    let mut samples = encoder.encode(&frame).expect("still usable");
    samples.extend(encoder.finish().expect("finish"));
    assert_eq!(samples.len(), 1);
    assert!(encoder.encode(&frame).is_err());
    assert!(encoder.codec_configuration().is_some());
}

#[test]
fn drops_mid_stream_and_reconfigures() {
    let config = config(Raster::new(320, 240), VideoCodec::Hevc, true, true);
    let mut encoder = VideoToolboxEncoder::new();
    for count in [40, 3] {
        encoder.configure(&config).expect("configure");
        for frame in &frames(&config, count) {
            encoder.encode(frame).expect("encode");
        }
    }
}
