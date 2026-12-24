// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use temperline_analysis::stabilisation::FrameCorrection;
use temperline_colour::ColourTable;
use temperline_model::{OutputFrame, Plane, Raster, Rational, ScanType, VideoFrame};

use crate::{CpuBackend, DetailLevel, EngineConfiguration, EngineError, VideoEngine};

const SOURCE: Raster = Raster::new(180, 148);
const HD: Raster = Raster::new(322, 182);
const SMALLEST: Raster = Raster::new(16, 16);
const COUNT: usize = 10;
const CUT: usize = 7;

struct Case {
    name: &'static str,
    configuration: EngineConfiguration,
    graded: bool,
    stabilised: bool,
}

fn case(name: &'static str, change: impl FnOnce(&mut EngineConfiguration)) -> Case {
    let mut configuration = EngineConfiguration {
        source: SOURCE,
        output: SOURCE,
        scan: ScanType::TopFirst,
        ten_bit: false,
        detail: DetailLevel::Off,
        draft: false,
        remaster: false,
    };
    change(&mut configuration);
    Case {
        name,
        configuration,
        graded: false,
        stabilised: false,
    }
}

fn upscaled(c: &mut EngineConfiguration) {
    c.output = HD;
    c.detail = DetailLevel::Natural;
}

fn cases() -> Vec<Case> {
    vec![
        case("deinterlace", |_| {}),
        case("scaled", upscaled),
        Case {
            graded: true,
            ..case("colour", |_| {})
        },
        Case {
            stabilised: true,
            ..case("stabilised", upscaled)
        },
        case("remaster", |c| {
            upscaled(c);
            c.remaster = true;
        }),
        Case {
            graded: true,
            stabilised: true,
            ..case("everything", |c| {
                upscaled(c);
                c.remaster = true;
                c.ten_bit = true;
            })
        },
        case("draft", |c| {
            c.draft = true;
            c.remaster = true;
        }),
        case("progressive", |c| {
            upscaled(c);
            c.scan = ScanType::Progressive;
            c.detail = DetailLevel::Crisp;
            c.remaster = true;
        }),
        case("smallest", |c| {
            c.source = SMALLEST;
            c.output = Raster::new(18, 18);
            c.detail = DetailLevel::Natural;
            c.remaster = true;
        }),
        case("tenbit", |c| {
            upscaled(c);
            c.scan = ScanType::BottomFirst;
            c.ten_bit = true;
        }),
    ]
}

fn plane(width: usize, height: usize, sample: impl Fn(usize, usize) -> u8) -> Plane {
    let samples = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Plane {
        width,
        height,
        samples: samples.map(|(x, y)| sample(x, y)).collect(),
    }
}

fn video_frame(luma: Plane, cb: Plane, cr: Plane, index: usize) -> VideoFrame {
    VideoFrame {
        luma,
        cb,
        cr,
        presentation_time: Rational::new(index as i64, 25),
        top_field_first: true,
        repeat_first_field: false,
        is_progressive: false,
        is_damaged: false,
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

fn scramble(x: usize, y: usize) -> usize {
    let mut value = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);
    ((value ^ (value >> 16)) & 255) as usize
}

fn noise(x: usize, y: usize) -> usize {
    let (column, row) = (x / 5, y / 5);
    let (right, below) = (x % 5, y % 5);
    let top = scramble(column, row) * (5 - right) + scramble(column + 1, row) * right;
    let bottom = scramble(column, row + 1) * (5 - right) + scramble(column + 1, row + 1) * right;
    (top * (5 - below) + bottom * below) / 25
}

fn sample(x: usize, y: usize, index: usize, kind: usize) -> u8 {
    let field = 2 * index + (y & 1);
    let scale = if kind == 0 { 1 } else { 2 };
    let (across, down) = (x * scale, y * scale);
    let scene = usize::from(index >= CUT);
    let drift = if (192..416).contains(&down) {
        field * 3
    } else {
        0
    };
    let square = (80 + field * 7..176 + field * 7).contains(&across) && (240..336).contains(&down);
    let grain = scramble(across / scale + index * 131, down / scale + kind * 977);
    let value = if kind == 0 {
        let texture = noise(across + drift, down + scene * 4096);
        let base = if scene == 0 {
            40 + texture * 150 / 255
        } else {
            130 + texture * 100 / 255
        };
        if square {
            200 - (across + down) % 24
        } else {
            base + grain % 3 - 1
        }
    } else {
        let tone = noise((across + drift) / 3 + kind * 512, down / 3 + scene * 1024);
        let base = 104 + tone * 48 / 255;
        if square {
            if kind == 1 { 90 } else { 170 }
        } else {
            base + grain % 9 - 4
        }
    };
    value as u8
}

fn frames(source: Raster) -> Vec<VideoFrame> {
    let (width, height) = (source.width, source.height);
    (0..COUNT)
        .map(|index| {
            let chroma = |kind| plane(width / 2, height / 2, |x, y| sample(x, y, index, kind));
            let luma = plane(width, height, |x, y| sample(x, y, index, 0));
            video_frame(luma, chroma(1), chroma(2), index)
        })
        .collect()
}

fn table() -> ColourTable {
    let mut table = ColourTable::identity();
    for value in &mut table.values {
        let [y, cb, cr] = *value;
        *value = [
            y * y * 0.25 + y * 0.7 + 0.02,
            0.5 + (cb - 0.5) * 1.15 + (y - 0.5) * 0.04,
            0.5 + (cr - 0.5) * 0.9 - (cb - 0.5) * 0.1,
        ];
    }
    table
}

fn render(case: &Case, frames: &[VideoFrame]) -> Result<Vec<OutputFrame>, EngineError> {
    let mut engine = VideoEngine::new(CpuBackend::new(), case.configuration)?;
    if case.graded {
        let graded = table();
        engine.set_colour(Box::new(move |_| graded.clone()));
    }
    if case.stabilised {
        let correction = FrameCorrection {
            x: 0.006,
            y: -0.004,
            angle: 0.008,
            zoom: 1.05,
        };
        engine.set_stabilisation(Box::new(move |_| Some(correction)));
    }
    let mut rendered = Vec::new();
    for frame in frames {
        rendered.extend(block_on(engine.process(frame, Rational::new(1, 25), None))?);
    }
    rendered.extend(block_on(engine.finish(None))?);
    Ok(rendered)
}

fn digest(frames: &[OutputFrame]) -> u64 {
    frames
        .iter()
        .flat_map(|frame| frame.luma.iter().chain(&frame.chroma))
        .fold(0xcbf2_9ce4_8422_2325, |state, &byte| {
            (state ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        })
}

const GOLDEN: [(&str, usize, u64); 10] = [
    ("deinterlace", 20, 2949198669809277669),
    ("scaled", 20, 13063043557828466689),
    ("colour", 20, 12834868897632522565),
    ("stabilised", 20, 8712389298547646687),
    ("remaster", 20, 18138760747297014818),
    ("everything", 20, 13400874117109389170),
    ("draft", 20, 15768392126383614593),
    ("progressive", 10, 10698652746524823354),
    ("smallest", 20, 8792655254154502068),
    ("tenbit", 20, 15892323681773926118),
];

fn digests() -> Result<Vec<(&'static str, usize, u64)>, EngineError> {
    cases()
        .iter()
        .map(|case| {
            let rendered = render(case, &frames(case.configuration.source))?;
            Ok((case.name, rendered.len(), digest(&rendered)))
        })
        .collect()
}

#[test]
fn output_matches_the_reference_bytes() -> Result<(), EngineError> {
    assert_eq!(digests()?, GOLDEN);
    Ok(())
}
