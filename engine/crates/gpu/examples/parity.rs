// SPDX-License-Identifier: AGPL-3.0-only

#[path = "../tests/support/mod.rs"]
pub mod support;

use std::path::Path;
use std::time::Instant;

use support::footage::{plane, video_frame};
use support::render::{block_on, configuration, engine};
use temperline_analysis::stabilisation::FrameCorrection;
use temperline_colour::ColourTable;
use temperline_gpu::{DetailLevel, EngineConfiguration, EngineError};
use temperline_model::{OutputFrame, Raster, Rational, ScanType, VideoFrame};

const SOURCE: Raster = Raster::new(720, 576);
const HD: Raster = Raster::new(1280, 720);
const COUNT: usize = 12;
const CUT: usize = 8;

struct Case {
    name: &'static str,
    configuration: EngineConfiguration,
    graded: bool,
    stabilised: bool,
}

fn case(name: &'static str, change: impl FnOnce(&mut EngineConfiguration)) -> Case {
    let mut configuration = configuration(SOURCE, SOURCE, ScanType::TopFirst);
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
            ..case("stabilised", |_| {})
        },
        case("remaster", |c| {
            upscaled(c);
            c.remaster = true;
        }),
        case("draft", |c| c.draft = true),
        case("progressive", |c| {
            upscaled(c);
            c.scan = ScanType::Progressive;
            c.detail = DetailLevel::Crisp;
        }),
        case("tenbit", |c| {
            upscaled(c);
            c.scan = ScanType::BottomFirst;
            c.ten_bit = true;
        }),
    ]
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

fn frames() -> Vec<VideoFrame> {
    let (width, height) = (SOURCE.width, SOURCE.height);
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
    let mut engine = engine(case.configuration)?;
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

#[derive(Default)]
struct Difference {
    total: f64,
    squared: f64,
    largest: f64,
    count: usize,
}

impl Difference {
    fn add(&mut self, measured: f64, reference: f64) {
        let delta = (measured - reference).abs();
        self.total += delta;
        self.squared += delta * delta;
        self.largest = self.largest.max(delta);
        self.count += 1;
    }

    fn report(&self, peak: f64) -> String {
        let error = self.squared / self.count as f64;
        let psnr = 10.0 * (peak * peak / error).log10();
        format!(
            "mean {:.4} max {:.0} psnr {psnr:.2}",
            self.total / self.count as f64,
            self.largest
        )
    }
}

fn compare(case: &Case, rendered: &[OutputFrame], reference: &[u8]) -> String {
    let ten_bit = case.configuration.ten_bit;
    let decode = |bytes: &[u8]| -> Vec<f64> {
        if ten_bit {
            bytes
                .chunks(2)
                .map(|p| f64::from(u16::from_le_bytes([p[0], p[1]]) >> 6))
                .collect()
        } else {
            bytes.iter().map(|&b| f64::from(b)).collect()
        }
    };
    let mut planes = [
        Difference::default(),
        Difference::default(),
        Difference::default(),
    ];
    let mut offset = 0;
    for frame in rendered {
        for (chroma, bytes) in [(false, &frame.luma), (true, &frame.chroma)] {
            let expected = reference
                .get(offset..offset + bytes.len())
                .unwrap_or_default();
            offset += bytes.len();
            for (index, (a, b)) in decode(bytes).into_iter().zip(decode(expected)).enumerate() {
                let plane = if chroma { 1 + index % 2 } else { 0 };
                planes[plane].add(a, b);
            }
        }
    }
    let peak = if ten_bit { 1023.0 } else { 255.0 };
    let lengths = if offset == reference.len() {
        ""
    } else {
        " LENGTH MISMATCH"
    };
    let report: Vec<_> = planes.iter().map(|p| p.report(peak)).collect();
    format!(
        "Y [{}] Cb [{}] Cr [{}]{lengths}",
        report[0], report[1], report[2]
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args().nth(1);
    let frames = frames();
    for case in cases() {
        let start = Instant::now();
        let rendered = render(&case, &frames)?;
        let speed = rendered.len() as f64 / start.elapsed().as_secs_f64();
        println!("{}: {} frames, {speed:.2} fps", case.name, rendered.len());
        if let Some(directory) = &directory {
            let path = Path::new(directory).join(format!("{}.raw", case.name));
            println!("  {}", compare(&case, &rendered, &std::fs::read(path)?));
        }
    }
    Ok(())
}
