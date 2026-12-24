// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Rational;

use super::audio::AudioState;
use super::bytes::Bytes;
use super::date::iso8601;
use super::entries;
use super::table::{SampleTable, Sizes};
use super::video::{VideoState, timescale};

const SECONDS_FROM_1904: i64 = 2_082_844_800;
const UNITY: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

struct Edit {
    delay: u64,
    length: u64,
    media_time: i64,
}

struct Track<'a> {
    id: u32,
    handler: &'a [u8; 4],
    timescale: u32,
    size: (u32, u32),
    edit: Edit,
    entry: Vec<u8>,
    description_version: u8,
    table: &'a SampleTable,
}

fn creation(recorded: Option<i64>) -> u64 {
    recorded
        .and_then(|seconds| u64::try_from(seconds.saturating_add(SECONDS_FROM_1904)).ok())
        .unwrap_or(0)
}

fn rescale(value: i64, from: u32, to: u32) -> i64 {
    let scaled = i128::from(value) * i128::from(to) + i128::from(from / 2);
    i64::try_from(scaled.div_euclid(i128::from(from.max(1)))).unwrap_or(i64::MAX)
}

fn positive(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn video_track(video: &VideoState) -> Track<'_> {
    let shown = video.earliest.max(0);
    let size = video.track.size;
    let side = |length: usize| u32::try_from(length).unwrap_or(0) << 16;
    Track {
        id: 1,
        handler: b"vide",
        timescale: timescale(video.track.pal),
        size: (side(size.width), side(size.height)),
        edit: Edit {
            delay: positive(shown),
            length: positive(video.latest.saturating_sub(shown)),
            media_time: shown.saturating_sub(video.first_decode).max(0),
        },
        entry: entries::video(&video.track),
        description_version: 0,
        table: &video.table,
    }
}

fn audio_track(audio: &AudioState, movie: u32, end: Option<Rational>) -> Track<'_> {
    let rate = audio.info.sample_rate;
    let in_movie = |time: Rational| {
        let scaled = i128::from(time.numerator()) * i128::from(movie);
        i64::try_from(scaled.div_euclid(i128::from(time.denominator()))).unwrap_or(i64::MAX)
    };
    let start = in_movie(audio.start);
    let skipped = in_movie(Rational::ZERO - audio.start).max(0);
    let total = rescale(
        i64::try_from(audio.table.media_duration()).unwrap_or(i64::MAX),
        rate,
        movie,
    );
    Track {
        id: 2,
        handler: b"soun",
        timescale: rate,
        size: (0, 0),
        edit: Edit {
            delay: positive(start),
            length: positive(end.map_or(total.saturating_sub(skipped), |end| {
                total
                    .saturating_sub(skipped)
                    .min(in_movie(end) - start.max(0))
            })),
            media_time: rescale(skipped, movie, rate),
        },
        entry: audio.entry.clone(),
        description_version: u8::from(u16::try_from(rate).is_err()),
        table: &audio.table,
    }
}

pub(crate) fn movie(
    video: &VideoState,
    audio: Option<&AudioState>,
    audio_end: Option<Rational>,
    recorded: Option<i64>,
) -> Vec<u8> {
    let scale = timescale(video.track.pal);
    let mut tracks = vec![video_track(video)];
    tracks.extend(
        audio
            .filter(|audio| audio.table.sizes.count() > 0)
            .map(|audio| audio_track(audio, scale, audio_end)),
    );
    let duration = tracks
        .iter()
        .map(|track| track.edit.delay + track.edit.length)
        .max()
        .unwrap_or(0);
    let created = creation(recorded);
    let mut output = Bytes::default();
    output.boxed(b"moov", |moov| {
        moov.full(b"mvhd", 1, 0, |header| {
            header.u64(created).u64(created).u32(scale).u64(duration);
            header.u32(0x0001_0000).u16(0x0100).zeros(10);
            matrix(header);
            header.zeros(24).u32(3);
        });
        tracks
            .iter()
            .for_each(|track| write_track(moov, track, created));
        if let Some(date) = recorded.and_then(iso8601) {
            moov.boxed(b"udta", |data| {
                data.boxed(b"date", |text| {
                    text.put(date.as_bytes());
                });
            });
        }
    });
    output.0
}

fn matrix(output: &mut Bytes) {
    UNITY.iter().for_each(|&value| {
        output.u32(value);
    });
}

fn write_track(moov: &mut Bytes, track: &Track<'_>, created: u64) {
    moov.boxed(b"trak", |trak| {
        trak.full(b"tkhd", 1, 3, |header| {
            let sound = track.handler == b"soun";
            header
                .u64(created)
                .u64(created)
                .u32(track.id)
                .u32(0)
                .u64(track.edit.delay + track.edit.length);
            header
                .zeros(8)
                .u16(0)
                .u16(u16::from(sound))
                .u16(if sound { 0x0100 } else { 0 })
                .u16(0);
            matrix(header);
            header.u32(track.size.0).u32(track.size.1);
        });
        write_edits(trak, &track.edit);
        write_media(trak, track, created);
    });
}

fn write_edits(trak: &mut Bytes, edit: &Edit) {
    trak.boxed(b"edts", |edts| {
        edts.full(b"elst", 1, 0, |list| {
            list.u32(if edit.delay > 0 { 2 } else { 1 });
            if edit.delay > 0 {
                list.u64(edit.delay).u64(u64::MAX).u32(0x0001_0000);
            }
            list.u64(edit.length)
                .u64(positive(edit.media_time))
                .u32(0x0001_0000);
        });
    });
}

fn write_media(trak: &mut Bytes, track: &Track<'_>, created: u64) {
    let sound = track.handler == b"soun";
    trak.boxed(b"mdia", |mdia| {
        mdia.full(b"mdhd", 1, 0, |header| {
            header
                .u64(created)
                .u64(created)
                .u32(track.timescale)
                .u64(track.table.media_duration());
            header.u16(0x55C4).u16(0);
        });
        mdia.full(b"hdlr", 0, 0, |handler| {
            handler.u32(0).put(track.handler).zeros(12);
            handler.put(if sound {
                b"SoundHandler\0"
            } else {
                b"VideoHandler\0"
            });
        });
        mdia.boxed(b"minf", |minf| {
            if sound {
                minf.full(b"smhd", 0, 0, |header| {
                    header.u32(0);
                });
            } else {
                minf.full(b"vmhd", 0, 1, |header| {
                    header.zeros(8);
                });
            }
            minf.boxed(b"dinf", |dinf| {
                dinf.full(b"dref", 0, 0, |references| {
                    references.u32(1).full(b"url ", 0, 1, |_| {});
                });
            });
            write_samples(minf, track);
        });
    });
}

fn count_of<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).unwrap_or(u32::MAX)
}

fn write_samples(minf: &mut Bytes, track: &Track<'_>) {
    let table = track.table;
    minf.boxed(b"stbl", |stbl| {
        stbl.full(b"stsd", track.description_version, 0, |description| {
            description.u32(1).put(&track.entry);
        });
        stbl.full(b"stts", 0, 0, |times| {
            times.u32(count_of(&table.durations.0));
            table.durations.0.iter().for_each(|&(count, delta)| {
                times.u32(count).u32(delta);
            });
        });
        write_composition(stbl, table);
        write_sync(stbl, table);
        write_chunk_map(stbl, table);
        write_sizes(stbl, &table.sizes);
        write_offsets(stbl, table);
    });
}

fn write_composition(stbl: &mut Bytes, table: &SampleTable) {
    if table.composition.0.iter().all(|&(_, offset)| offset == 0) {
        return;
    }
    stbl.full(b"ctts", 1, 0, |offsets| {
        offsets.u32(count_of(&table.composition.0));
        table.composition.0.iter().for_each(|&(count, offset)| {
            offsets.u32(count).put(&offset.to_be_bytes());
        });
    });
}

fn write_sync(stbl: &mut Bytes, table: &SampleTable) {
    if table.composition.0.is_empty() || count_of(&table.sync) == table.sizes.count() {
        return;
    }
    stbl.full(b"stss", 0, 0, |sync| {
        sync.u32(count_of(&table.sync));
        table.sync.iter().for_each(|&number| {
            sync.u32(number);
        });
    });
}

fn write_chunk_map(stbl: &mut Bytes, table: &SampleTable) {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for (number, chunk) in (1u32..).zip(&table.chunks) {
        if runs.last().is_none_or(|run| run.1 != chunk.samples) {
            runs.push((number, chunk.samples));
        }
    }
    stbl.full(b"stsc", 0, 0, |map| {
        map.u32(count_of(&runs));
        runs.iter().for_each(|&(first, samples)| {
            map.u32(first).u32(samples).u32(1);
        });
    });
}

fn write_sizes(stbl: &mut Bytes, sizes: &Sizes) {
    stbl.full(b"stsz", 0, 0, |output| match sizes {
        Sizes::Uniform { size, count } => {
            output.u32(*size).u32(*count);
        }
        Sizes::Each(each) => {
            output.u32(0).u32(count_of(each));
            each.iter().for_each(|&size| {
                output.u32(size);
            });
        }
    });
}

fn write_offsets(stbl: &mut Bytes, table: &SampleTable) {
    let wide = table
        .chunks
        .last()
        .is_some_and(|chunk| chunk.offset > u64::from(u32::MAX));
    stbl.full(if wide { b"co64" } else { b"stco" }, 0, 0, |offsets| {
        offsets.u32(count_of(&table.chunks));
        table.chunks.iter().for_each(|chunk| {
            if wide {
                offsets.u64(chunk.offset);
            } else {
                offsets.u32(u32::try_from(chunk.offset).unwrap_or(u32::MAX));
            }
        });
    });
}
