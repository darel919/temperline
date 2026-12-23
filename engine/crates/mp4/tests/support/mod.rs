// SPDX-License-Identifier: AGPL-3.0-only

use std::path::{Path, PathBuf};
use std::process::Command;

use temperline_model::{EncodedSample, Raster, Rational, VideoCodec};

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("temperline-mp4-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn run(program: &str, arguments: &[&str]) -> Vec<u8> {
    let output = Command::new(program).args(arguments).output().unwrap();
    assert!(
        output.status.success(),
        "{program} {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

pub fn ffmpeg(arguments: &str, target: &Path) {
    let mut list: Vec<&str> = "-v error -y".split(' ').collect();
    list.extend(arguments.split(' '));
    list.push(target.to_str().unwrap());
    run("ffmpeg", &list);
}

pub fn probe_field(path: &Path, stream: &str, entries: &str) -> String {
    let entries = format!("stream={entries}");
    let path = path.to_str().unwrap();
    let arguments = [
        "-v",
        "error",
        "-count_frames",
        "-select_streams",
        stream,
        "-show_entries",
        &entries,
    ];
    let output = run(
        "ffprobe",
        &[&arguments[..], &["-of", "default=nw=1", path]].concat(),
    );
    String::from_utf8(output).unwrap()
}

pub fn audio_bytes(path: &Path, format: &str) -> Vec<u8> {
    let path = path.to_str().unwrap();
    let codec = if format == "data" {
        "copy"
    } else {
        "pcm_s24le"
    };
    run(
        "ffmpeg",
        &[
            "-v", "error", "-i", path, "-map", "0:a", "-c:a", codec, "-f", format, "-",
        ],
    )
}

fn number(line: &str, key: &str) -> Option<i64> {
    line.split('|')
        .find_map(|field| field.strip_prefix(key)?.strip_prefix('=')?.parse().ok())
}

pub struct Encoded {
    pub configuration: Vec<u8>,
    pub samples: Vec<EncodedSample>,
    pub size: Raster,
    pub codec: VideoCodec,
}

fn configuration(path: &str) -> Vec<u8> {
    let arguments = [
        "-v",
        "error",
        "-select_streams",
        "v",
        "-show_data",
        "-show_entries",
        "stream=extradata",
        path,
    ];
    let text = String::from_utf8(run("ffprobe", &arguments)).unwrap();
    let digits: String = text
        .lines()
        .filter_map(|line| line.split_once(": "))
        .flat_map(|(_, rest)| rest.get(..40).unwrap_or(rest).split_whitespace())
        .collect();
    (0..digits.len() / 2)
        .map(|at| u8::from_str_radix(&digits[at * 2..at * 2 + 2], 16).unwrap())
        .collect()
}

pub fn encode(
    scratch: &Scratch,
    codec: VideoCodec,
    size: Raster,
    rate: Rational,
    frames: u32,
) -> Encoded {
    let encoder = if codec == VideoCodec::Hevc {
        "hevc_videotoolbox"
    } else {
        "h264_videotoolbox"
    };
    let path = scratch.path("video.mp4");
    ffmpeg(
        &format!(
            "-f lavfi -i testsrc2=size={}x{}:rate={}/{} -frames:v {frames} -pix_fmt yuv420p -c:v {encoder} -bf 2 -g 25 -b:v 2M -video_track_timescale {}",
            size.width,
            size.height,
            rate.numerator(),
            rate.denominator(),
            rate.numerator()
        ),
        &path,
    );
    let bytes = std::fs::read(&path).unwrap();
    let name = path.to_str().unwrap();
    let entries = "packet=pts,dts,duration,size,pos,flags";
    let listing = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_entries",
            entries,
            "-of",
            "compact",
            name,
        ],
    );
    let time = |ticks: i64| Rational::new(ticks, rate.numerator());
    let samples = String::from_utf8(listing)
        .unwrap()
        .lines()
        .map(|line| {
            let at = number(line, "pos").unwrap() as usize;
            EncodedSample {
                data: bytes[at..at + number(line, "size").unwrap() as usize].to_vec(),
                presentation: time(number(line, "pts").unwrap()),
                decode: time(number(line, "dts").unwrap()),
                duration: time(number(line, "duration").unwrap()),
                keyframe: line.contains("flags=K"),
            }
        })
        .collect();
    Encoded {
        configuration: configuration(name),
        samples,
        size,
        codec,
    }
}
