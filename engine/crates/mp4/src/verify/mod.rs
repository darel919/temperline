// SPDX-License-Identifier: AGPL-3.0-only

mod boxes;
mod samples;

use temperline_model::{ByteSource, Raster, Rational, VideoCodec};

use crate::audio::header::channel_count;
use crate::writer::entries::colour;
use boxes::{be16, be32, be64, child, children, header};

const MAXIMUM_MOVIE_BYTES: u64 = 256 << 20;
const VISUAL_ENTRY_BYTES: usize = 78;
const AUDIO_ENTRY_BYTES: usize = 28;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expectation {
    pub frames: u64,
    pub duration: Rational,
    pub size: Raster,
    pub codec: VideoCodec,
    pub pal: bool,
    pub audio_channels: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifyError(pub &'static str);

impl std::fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the finished movie failed the {} check", self.0)
    }
}

impl std::error::Error for VerifyError {}

fn check(condition: bool, name: &'static str) -> Result<(), VerifyError> {
    if condition {
        Ok(())
    } else {
        Err(VerifyError(name))
    }
}

fn read(source: &dyn ByteSource, offset: u64, buffer: &mut [u8]) -> usize {
    let mut filled = 0;
    while filled < buffer.len() {
        match source.read_at(offset.saturating_add(filled as u64), &mut buffer[filled..]) {
            0 => break,
            count => filled = filled.saturating_add(count).min(buffer.len()),
        }
    }
    filled
}

fn movie_box(source: &dyn ByteSource) -> Option<Vec<u8>> {
    let mut offset = 0;
    while offset < source.len() {
        let mut head = [0; 16];
        let count = read(source, offset, &mut head);
        let found = header(&head[..count], source.len() - offset)?;
        if &found.kind == b"moov" {
            let length = found.size - found.header;
            let mut body = vec![
                0;
                usize::try_from(length)
                    .ok()
                    .filter(|_| length <= MAXIMUM_MOVIE_BYTES)?
            ];
            return (read(source, offset + found.header, &mut body) == body.len()).then_some(body);
        }
        offset += found.size;
    }
    None
}

fn track<'a>(movie: &'a [u8], handler: &[u8; 4]) -> Option<&'a [u8]> {
    children(movie)
        .filter(|(kind, _)| kind == b"trak")
        .map(|(_, body)| body)
        .find(|body| {
            child(body, &[b"mdia", b"hdlr"]).and_then(|found| found.get(8..12)) == Some(handler)
        })
}

fn entry(table: &[u8]) -> Option<([u8; 4], &[u8])> {
    children(child(table, &[b"stsd"])?.get(8..)?).next()
}

fn movie_timescale(movie: &[u8]) -> Option<u32> {
    let mvhd = child(movie, &[b"mvhd"])?;
    be32(mvhd, if mvhd.first() == Some(&1) { 20 } else { 12 }).filter(|&scale| scale > 0)
}

fn presented(track: &[u8]) -> Option<u64> {
    let list = child(track, &[b"edts", b"elst"])?;
    let wide = list.first() == Some(&1);
    let stride = if wide { 20 } else { 12 };
    let count = usize::try_from(be32(list, 4)?)
        .ok()?
        .min(list.len().saturating_sub(8) / stride);
    (0..count)
        .map(|index| 8 + index * stride)
        .try_fold(0u64, |total, at| {
            let (length, media) = if wide {
                (be64(list, at)?, be64(list, at + 8)?)
            } else {
                (u64::from(be32(list, at)?), u64::from(be32(list, at + 4)?))
            };
            let empty = media == if wide { u64::MAX } else { u64::from(u32::MAX) };
            total.checked_add(if empty { 0 } else { length })
        })
}

fn check_picture(table: &[u8], expected: &Expectation) -> Result<(), VerifyError> {
    let (kind, body) = entry(table).ok_or(VerifyError("video format"))?;
    let (wanted, configuration) = match expected.codec {
        VideoCodec::Hevc => (b"hvc1", b"hvcC"),
        VideoCodec::H264 => (b"avc1", b"avcC"),
    };
    check(&kind == wanted, "codec")?;
    let size = (
        be16(body, 24).map(usize::from),
        be16(body, 26).map(usize::from),
    );
    check(
        size == (Some(expected.size.width), Some(expected.size.height)),
        "size",
    )?;
    let extensions = body.get(VISUAL_ENTRY_BYTES..).unwrap_or_default();
    check(
        child(extensions, &[configuration]).is_some(),
        "codec configuration",
    )?;
    let colr = child(extensions, &[b"colr"]).filter(|found| found.starts_with(b"nclx"));
    let colr = colr.ok_or(VerifyError("colour tags"))?;
    let [primaries, transfer, matrix] = colour(expected.pal).map(Some);
    check(be16(colr, 4) == primaries, "colour primaries")?;
    check(be16(colr, 6) == transfer, "transfer function")?;
    check(be16(colr, 8) == matrix, "colour matrix")?;
    check(
        colr.get(10).is_some_and(|range| range & 0x80 == 0),
        "video range",
    )
}

fn check_video(movie: &[u8], length: u64, expected: &Expectation) -> Result<(), VerifyError> {
    let video = track(movie, b"vide").ok_or(VerifyError("video track"))?;
    let table = child(video, &[b"mdia", b"minf", b"stbl"]).ok_or(VerifyError("video track"))?;
    check_picture(table, expected)?;
    check(
        samples::count(table, length)? == expected.frames,
        "frame count",
    )?;
    let scale = movie_timescale(movie).ok_or(VerifyError("duration"))?;
    let ticks = presented(video)
        .and_then(|ticks| i64::try_from(ticks).ok())
        .ok_or(VerifyError("duration"))?;
    let difference = Rational::new(ticks, i64::from(scale)) - expected.duration;
    let limit = Rational::new(1, 10);
    check(
        difference < limit && difference > Rational::ZERO - limit,
        "duration",
    )
}

fn channels(table: &[u8]) -> Option<u16> {
    let (kind, body) = entry(table)?;
    if &kind != b"ac-3" {
        return be16(body, 16);
    }
    let dac3 = child(body.get(AUDIO_ENTRY_BYTES..)?, &[b"dac3"])?;
    let packed = be16(dac3, 1)?;
    Some(channel_count((packed >> 11) as u8, (packed >> 10) as u8))
}

fn check_audio(movie: &[u8], length: u64, expected: u16) -> Result<(), VerifyError> {
    let table = track(movie, b"soun").and_then(|audio| child(audio, &[b"mdia", b"minf", b"stbl"]));
    let table = table.ok_or(VerifyError("audio track"))?;
    check(samples::count(table, length)? > 0, "audio samples")?;
    check(channels(table) == Some(expected), "audio channels")
}

pub fn verify(source: &dyn ByteSource, expected: &Expectation) -> Result<(), VerifyError> {
    let movie = movie_box(source).ok_or(VerifyError("movie header"))?;
    check_video(&movie, source.len(), expected)?;
    match expected.audio_channels {
        Some(wanted) => check_audio(&movie, source.len(), wanted),
        None => Ok(()),
    }
}
