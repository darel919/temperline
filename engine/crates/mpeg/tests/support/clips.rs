// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use temperline_model::{ByteSource, FrameSource, MediaError, VideoFrame};
use temperline_mpeg::video::{ParallelVideoReader, VideoReader};

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "temperline-mpeg-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        assert!(
            std::fs::create_dir_all(&path).is_ok(),
            "cannot create {path:?}"
        );
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

pub fn ffmpeg_available() -> bool {
    let found = Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !found {
        eprintln!("SKIPPED: ffmpeg is not on PATH");
    }
    found
}

pub fn ffmpeg(arguments: &[&OsStr]) {
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-y"])
        .args(arguments)
        .status();
    assert!(
        status.is_ok_and(|status| status.success()),
        "ffmpeg failed: {arguments:?}"
    );
}

pub struct Format {
    pub size: &'static str,
    pub rate: &'static str,
}

pub const PAL: Format = Format {
    size: "720x576",
    rate: "50",
};

pub fn encode(
    scratch: &Scratch,
    format: &Format,
    seconds: u32,
    noise: bool,
    encoder: &[&str],
) -> PathBuf {
    let path = scratch.0.join("clip.mpg");
    let input = format!(
        "testsrc2=size={}:rate={}:duration={seconds}",
        format.size, format.rate
    );
    let grain = if noise { "noise=alls=24:allf=t," } else { "" };
    let filter = format!("{grain}tinterlace=interleave_top,fieldorder=tff");
    let mut arguments = vec![
        "-f", "lavfi", "-i", &input, "-vf", &filter, "-pix_fmt", "yuv420p",
    ];
    arguments.extend_from_slice(encoder);
    let mut arguments: Vec<&OsStr> = arguments.into_iter().map(OsStr::new).collect();
    arguments.push(path.as_os_str());
    ffmpeg(&arguments);
    path
}

pub fn drain(mut reader: impl FrameSource) -> (Vec<VideoFrame>, Option<MediaError>) {
    let mut frames = Vec::new();
    loop {
        match reader.next_frame() {
            Ok(Some(frame)) => frames.push(frame),
            Ok(None) => return (frames, None),
            Err(error) => return (frames, Some(error)),
        }
        assert!(frames.len() < 100_000, "decoder does not terminate");
    }
}

pub fn serial(data: Vec<u8>) -> (Vec<VideoFrame>, Option<MediaError>) {
    let source: Arc<dyn ByteSource> = Arc::new(data);
    VideoReader::new(source).map_or_else(|error| (Vec::new(), Some(error)), drain)
}

pub fn parallel(data: Vec<u8>, threads: usize) -> (Vec<VideoFrame>, Option<MediaError>) {
    let source: Arc<dyn ByteSource> = Arc::new(data);
    ParallelVideoReader::starting_at(source, 0, None, threads)
        .map_or_else(|error| (Vec::new(), Some(error)), drain)
}
