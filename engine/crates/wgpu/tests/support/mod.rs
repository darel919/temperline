// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use temperline_analysis::stabilisation::FrameCorrection;
use temperline_colour::ColourTable;
use temperline_gpu::{DetailLevel, EngineConfiguration, EngineError, FilterBackend, VideoEngine};
use temperline_model::{OutputFrame, Plane, Raster, Rational, ScanType, VideoFrame};

pub const SOURCE: Raster = Raster::new(720, 576);
pub const HD: Raster = Raster::new(1280, 720);
const CUT: usize = 8;

#[derive(Clone, Copy)]
pub struct Case {
    pub name: &'static str,
    pub configuration: EngineConfiguration,
    pub graded: bool,
    pub stabilised: bool,
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

pub fn case(name: &'static str, change: impl FnOnce(&mut EngineConfiguration)) -> Case {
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

pub fn upscaled(configuration: &mut EngineConfiguration) {
    configuration.output = HD;
    configuration.detail = DetailLevel::Natural;
}

fn hash(x: usize, y: usize) -> usize {
    let mut value = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);
    ((value ^ (value >> 16)) & 255) as usize
}

fn noise(x: usize, y: usize) -> usize {
    let (column, row) = (x / 5, y / 5);
    let (right, below) = (x % 5, y % 5);
    let top = hash(column, row) * (5 - right) + hash(column + 1, row) * right;
    let bottom = hash(column, row + 1) * (5 - right) + hash(column + 1, row + 1) * right;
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
    let grain = hash(across / scale + index * 131, down / scale + kind * 977);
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

fn plane(width: usize, height: usize, index: usize, kind: usize) -> Plane {
    let samples = (0..width * height)
        .map(|at| sample(at % width, at / width, index, kind))
        .collect();
    Plane {
        width,
        height,
        samples,
    }
}

pub fn frames(count: usize) -> Vec<VideoFrame> {
    let (width, height) = (SOURCE.width, SOURCE.height);
    (0..count)
        .map(|index| VideoFrame {
            luma: plane(width, height, index, 0),
            cb: plane(width / 2, height / 2, index, 1),
            cr: plane(width / 2, height / 2, index, 2),
            presentation_time: Rational::new(index as i64, 25),
            top_field_first: true,
            repeat_first_field: false,
            is_progressive: false,
            is_damaged: false,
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

pub fn engine<B: FilterBackend>(backend: B, case: &Case) -> Result<VideoEngine<B>, EngineError> {
    let mut engine = VideoEngine::new(backend, case.configuration)?;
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
    Ok(engine)
}

pub fn render<B: FilterBackend>(
    engine: &mut VideoEngine<B>,
    frames: &[VideoFrame],
) -> Result<Vec<OutputFrame>, EngineError> {
    let mut rendered = Vec::new();
    for frame in frames {
        rendered.extend(block_on(engine.process(frame, Rational::new(1, 25), None))?);
    }
    rendered.extend(block_on(engine.finish(None))?);
    Ok(rendered)
}
