// SPDX-License-Identifier: AGPL-3.0-only

mod large;

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use crate::support::{Encoded, Scratch, audio_bytes, encode, ffmpeg, probe_field};
use temperline_model::{
    AudioCodec, AudioPacket, ByteSource, DisplayShape, Raster, Rational, ScanType, VideoCodec,
};
use temperline_mp4::{
    AudioReader, AudioTrack, Expectation, MovieWriter, VideoTrack, probe, verify,
};

struct Case {
    name: &'static str,
    codec: VideoCodec,
    pal: bool,
    audio: &'static str,
    expected: AudioCodec,
    channels: u16,
    sample_rate: u32,
}

const fn case(
    name: &'static str,
    codec: VideoCodec,
    pal: bool,
    audio: &'static str,
    expected: AudioCodec,
) -> Case {
    Case {
        name,
        codec,
        pal,
        audio,
        expected,
        channels: 2,
        sample_rate: 48_000,
    }
}

fn source(scratch: &Scratch, case: &Case) -> Arc<dyn ByteSource> {
    let (size, rate) = if case.pal {
        ("720x576", "25")
    } else {
        ("720x480", "30000/1001")
    };
    let path = scratch.path("source.vob");
    ffmpeg(
        &format!(
            "-f lavfi -i testsrc2=size={size}:rate={rate} -f lavfi -i sine=sample_rate={} -t 2 -c:v mpeg2video -vf setfield=tff -flags +ildct+ilme -bf 2 -b:v 4M -aspect 16:9 -ac {} {} -f vob",
            case.sample_rate, case.channels, case.audio
        ),
        &path,
    );
    Arc::new(std::fs::read(path).unwrap())
}

fn packets(source: &Arc<dyn ByteSource>) -> Vec<AudioPacket> {
    let mut reader = AudioReader::new(source.clone()).unwrap();
    std::iter::from_fn(|| reader.next_packet().unwrap()).collect()
}

fn write(path: &Path, case: &Case, video: &Encoded, audio: &[AudioPacket]) {
    let track = VideoTrack {
        codec: video.codec,
        size: video.size,
        pal: case.pal,
        configuration: video.configuration.clone(),
    };
    let sound = AudioTrack {
        info: audio[0].info,
        first_packet: audio[0].data.clone(),
    };
    let file = File::create(path).unwrap();
    let mut writer = MovieWriter::new(file, track, Some(sound), Some(1_000_000_000)).unwrap();
    let mut pending = audio.iter().peekable();
    for sample in &video.samples {
        while let Some(packet) = pending.next_if(|packet| packet.time <= sample.decode) {
            writer.add_audio(packet.clone()).unwrap();
        }
        writer.add_video(sample.clone()).unwrap();
    }
    pending.for_each(|packet| writer.add_audio(packet.clone()).unwrap());
    writer.finish().unwrap();
}

fn check_streams(output: &Path, case: &Case, frames: u32) {
    let rate = if case.pal { "50/1" } else { "60000/1001" };
    let codec = if case.codec == VideoCodec::Hevc {
        "hevc"
    } else {
        "h264"
    };
    let primaries = if case.pal { "bt470bg" } else { "smpte170m" };
    let entries = "codec_name,r_frame_rate,avg_frame_rate,color_range,color_space,color_transfer,color_primaries,nb_read_frames";
    let video = probe_field(output, "v", entries);
    for wanted in [
        format!("codec_name={codec}"),
        format!("r_frame_rate={rate}"),
        format!("avg_frame_rate={rate}"),
        format!("nb_read_frames={frames}"),
        "color_range=tv".into(),
        "color_space=smpte170m".into(),
        "color_transfer=bt709".into(),
    ] {
        assert!(
            video.contains(&wanted),
            "{}: {wanted} missing in {video}",
            case.name
        );
    }
    let shown = video
        .lines()
        .find_map(|line| line.strip_prefix("color_primaries="))
        .unwrap_or_default();
    assert!(
        shown == primaries || (case.pal && shown == "ebu3213"),
        "{}: primaries {shown}",
        case.name
    );
    let audio = probe_field(output, "a", "channels,sample_rate,channel_layout");
    if case.channels == 6 {
        assert!(audio.contains("channel_layout=5.1"), "{audio}");
    }
    assert!(
        audio.contains(&format!("channels={}", case.channels)),
        "{audio}"
    );
    assert!(
        audio.contains(&format!("sample_rate={}", case.sample_rate)),
        "{audio}"
    );
}

fn round_trip(case: &Case) {
    let scratch = Scratch::new(case.name);
    let input = source(&scratch, case);
    let info = probe(input.clone()).unwrap();
    assert_eq!(
        info.raster,
        Raster::new(720, if case.pal { 576 } else { 480 })
    );
    assert_eq!(
        info.frame_rate,
        if case.pal {
            Rational::integer(25)
        } else {
            Rational::new(30000, 1001)
        }
    );
    assert_eq!(info.scan, ScanType::TopFirst);
    assert_eq!(info.shape, DisplayShape::SixteenByNine);
    assert!((info.duration.seconds() - 2.0).abs() < 0.1);
    let audio = info.audio.unwrap();
    assert_eq!(
        (audio.codec, audio.channels, audio.sample_rate),
        (case.expected, case.channels, case.sample_rate)
    );

    let rate = if case.pal {
        Rational::integer(50)
    } else {
        Rational::new(60000, 1001)
    };
    let frames = 100;
    let video = encode(&scratch, case.codec, info.raster, rate, frames);
    let sound = packets(&input);
    let output = scratch.path("output.mp4");
    write(&output, case, &video, &sound);

    check_streams(&output, case, frames);
    let original = scratch.path("source.vob");
    let format = if case.expected == AudioCodec::Lpcm {
        "s24le"
    } else {
        "data"
    };
    let written = audio_bytes(&output, format);
    let copied: Vec<u8> = sound
        .iter()
        .flat_map(|packet| packet.data.iter().copied())
        .collect();
    if case.expected != AudioCodec::Lpcm {
        assert!(written == copied, "{}: copied packets differ", case.name);
    }
    let reference = audio_bytes(&original, format);
    assert!(
        written == reference,
        "{}: {} bytes written, {} in source",
        case.name,
        written.len(),
        reference.len()
    );

    let expectation = Expectation {
        frames: u64::from(frames),
        duration: Rational::integer(i64::from(frames))
            * Rational::new(rate.denominator(), rate.numerator()),
        size: info.raster,
        codec: case.codec,
        pal: case.pal,
        audio_channels: Some(case.channels),
    };
    let bytes = std::fs::read(&output).unwrap();
    verify(&bytes, &expectation).unwrap();
    let date = b"date2001-09-09T01:46:40Z";
    assert!(bytes.windows(date.len()).any(|window| window == date));
    if u16::try_from(case.sample_rate).is_err() {
        let exact = [&b"srat\0\0\0\0"[..], &case.sample_rate.to_be_bytes()].concat();
        assert!(bytes.windows(exact.len()).any(|window| window == exact));
        std::fs::copy(&output, std::env::temp_dir().join("pcm96-checked.mp4")).unwrap();
    }
    let wrong = Expectation {
        frames: expectation.frames + 1,
        ..expectation.clone()
    };
    assert_eq!(verify(&bytes, &wrong).unwrap_err().0, "frame count");
    reject_damage(&bytes, &expectation);
}

fn reject_damage(bytes: &[u8], expectation: &Expectation) {
    for length in (0..bytes.len()).step_by(bytes.len() / 97 + 1) {
        assert!(verify(&bytes[..length].to_vec(), expectation).is_err());
    }
    let movie = bytes
        .windows(4)
        .rposition(|window| window == b"moov")
        .unwrap();
    for at in (movie + 4..bytes.len()).step_by(3) {
        let mut damaged = bytes.to_vec();
        damaged[at] = 0xFF;
        let _ = verify(&damaged, expectation);
    }
}

#[test]
fn pal_hevc_with_ac3() {
    round_trip(&case(
        "ac3",
        VideoCodec::Hevc,
        true,
        "-c:a ac3 -b:a 192k",
        AudioCodec::Ac3,
    ));
}

#[test]
fn pal_h264_with_ac3_surround_and_mono() {
    for (name, channels) in [("ac3-surround", 6), ("ac3-mono", 1)] {
        let mut case = case(
            name,
            VideoCodec::H264,
            true,
            "-c:a ac3 -b:a 448k",
            AudioCodec::Ac3,
        );
        case.channels = channels;
        round_trip(&case);
    }
}

#[test]
fn ntsc_h264_with_layer2() {
    round_trip(&case(
        "mp2",
        VideoCodec::H264,
        false,
        "-c:a mp2 -b:a 224k",
        AudioCodec::MpegLayer2,
    ));
}

#[test]
fn pal_h264_with_pcm16() {
    round_trip(&case(
        "pcm16",
        VideoCodec::H264,
        true,
        "-c:a pcm_dvd -sample_fmt s16",
        AudioCodec::Lpcm,
    ));
}

#[test]
fn ntsc_hevc_with_pcm24_surround() {
    let mut surround = case(
        "pcm24",
        VideoCodec::Hevc,
        false,
        "-c:a pcm_dvd -sample_fmt s32",
        AudioCodec::Lpcm,
    );
    surround.channels = 6;
    round_trip(&surround);
}

#[test]
fn pal_hevc_with_pcm24_mono() {
    let mut mono = case(
        "mono",
        VideoCodec::Hevc,
        true,
        "-c:a pcm_dvd -sample_fmt s32",
        AudioCodec::Lpcm,
    );
    mono.channels = 1;
    round_trip(&mono);
}

#[test]
fn garbage_never_panics() {
    let mut seed = 7u32;
    let noise: Vec<u8> = (0..1 << 18)
        .map(|index| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            if index % 512 < 4 {
                [0, 0, 1, 0xBA][index % 512]
            } else {
                (seed >> 16) as u8
            }
        })
        .collect();
    let input: Arc<dyn ByteSource> = Arc::new(noise.clone());
    assert!(probe(input.clone()).is_err());
    if let Ok(mut reader) = AudioReader::new(input) {
        while let Ok(Some(_)) = reader.next_packet() {}
    }
    let expectation = Expectation {
        frames: 1,
        duration: Rational::integer(1),
        size: Raster::new(720, 576),
        codec: VideoCodec::Hevc,
        pal: true,
        audio_channels: None,
    };
    assert!(verify(&noise, &expectation).is_err());
}

#[test]
fn pal_h264_with_pcm_96khz() {
    let mut fast = case(
        "pcm96",
        VideoCodec::H264,
        true,
        "-c:a pcm_dvd -sample_fmt s16",
        AudioCodec::Lpcm,
    );
    fast.sample_rate = 96_000;
    round_trip(&fast);
}
