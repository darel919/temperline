// SPDX-License-Identifier: AGPL-3.0-only

pub mod support;

use support::footage::{frame_period, plane, video_frame};
use support::render::{block_on, configuration, engine, mean, pictures, psnr, run};
use temperline_gpu::{EngineConfiguration, EngineError};
use temperline_model::{Plane, Raster, Rational, ScanType, VideoFrame};

const SIZE: Raster = Raster::new(352, 288);
const RECORDED: Raster = Raster::new(264, 216);
const FIELDS: usize = 20;
const SCORED: std::ops::Range<usize> = 6..14;
const TAPS: [f64; 4] = [0.125, 0.375, 0.625, 0.875];

fn picture(raster: Raster, scene: impl Fn(f64, f64) -> f64) -> Plane {
    let footprint = SIZE.width as f64 / raster.width as f64;
    plane(raster.width, raster.height, |x, y| {
        let mut total = 0.0;
        for down in TAPS {
            for along in TAPS {
                total += scene(
                    (x as f64 + along) * footprint,
                    (y as f64 + down) * footprint,
                );
            }
        }
        (total / 16.0).round().clamp(0.0, 255.0) as u8
    })
}

fn interlaced(pictures: &[Plane]) -> Vec<VideoFrame> {
    pictures
        .chunks(2)
        .enumerate()
        .map(|(index, pair)| {
            let mut woven = pair[0].clone();
            for row in (1..RECORDED.height).step_by(2) {
                let range = row * RECORDED.width..(row + 1) * RECORDED.width;
                woven.samples[range.clone()].copy_from_slice(&pair[1].samples[range]);
            }
            let chroma = || Plane::filled(RECORDED.width / 2, RECORDED.height / 2, 128);
            video_frame(woven, chroma(), chroma(), index)
        })
        .collect()
}

fn upscaling(remaster: bool, draft: bool) -> EngineConfiguration {
    let base = configuration(RECORDED, SIZE, ScanType::TopFirst);
    EngineConfiguration {
        remaster,
        draft,
        ..base
    }
}

type Planes = Vec<Vec<u8>>;

fn render(
    scene: impl Fn(usize, f64, f64) -> f64,
    remaster: bool,
) -> Result<(Planes, Planes), EngineError> {
    let truth = (0..FIELDS)
        .map(|field| picture(SIZE, |x, y| scene(field, x, y)).samples)
        .collect();
    let source: Vec<_> = (0..FIELDS)
        .map(|field| picture(RECORDED, |x, y| scene(field, x, y)))
        .collect();
    let rendered = run(&interlaced(&source), upscaling(remaster, false))?;
    Ok((
        pictures(&rendered).into_iter().map(|p| p.luma).collect(),
        truth,
    ))
}

fn noise(column: i64, row: i64) -> f64 {
    let mut value = column
        .wrapping_mul(374_761_393)
        .wrapping_add(row.wrapping_mul(668_265_263)) as u32;
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);
    f64::from((value ^ (value >> 16)) & 255)
}

fn texture(x: f64, y: f64) -> f64 {
    let (across, down) = (x / 2.5, y / 2.5);
    let (column, row) = (across.floor() as i64, down.floor() as i64);
    let (right, below) = (across - column as f64, down - row as f64);
    let top = noise(column, row) * (1.0 - right) + noise(column + 1, row) * right;
    let bottom = noise(column, row + 1) * (1.0 - right) + noise(column + 1, row + 1) * right;
    50.0 + (top * (1.0 - below) + bottom * below) * 0.6
}

fn scored(output: &Planes, truth: &Planes) -> f64 {
    let total: f64 = SCORED
        .map(|field| psnr(&output[field], &truth[field]))
        .sum();
    total / SCORED.len() as f64
}

#[test]
fn neighbouring_fields_restore_detail_one_field_cannot_hold() -> Result<(), EngineError> {
    let scene =
        |field: usize, x: f64, y: f64| texture(x + 0.35 * field as f64, y + 0.7 * field as f64);
    let (plain, truth) = render(scene, false)?;
    let (recovered, _) = render(scene, true)?;
    let (before, after) = (scored(&plain, &truth), scored(&recovered, &truth));
    assert!(after >= before + 1.0, "plain {before} recovered {after}");
    Ok(())
}

fn drifting(field: usize, x: f64, y: f64) -> f64 {
    texture((x + 0.7 * field as f64) / 6.0, y / 6.0)
}

fn gain_on_grain(amplitude: f64) -> Result<f64, EngineError> {
    let grainy = |field: usize, x: f64, y: f64| {
        let grain = noise(x as i64 + 911 * field as i64, y as i64);
        drifting(field, x, y) + (grain - 127.5) * amplitude
    };
    let (_, truth) = render(drifting, false)?;
    let (plain, _) = render(grainy, false)?;
    let (steadied, _) = render(grainy, true)?;
    Ok(scored(&steadied, &truth) - scored(&plain, &truth))
}

#[test]
fn light_and_heavy_grain_are_averaged_away_along_motion() -> Result<(), EngineError> {
    let gains = [gain_on_grain(0.04)?, gain_on_grain(0.16)?];
    assert!(gains.iter().all(|&gain| gain >= 2.0), "{gains:?}");
    Ok(())
}

#[test]
fn a_flash_is_not_mistaken_for_grain() -> Result<(), EngineError> {
    const FLASH: usize = 10;
    let lit = |field: usize, x: f64, y: f64| {
        drifting(field, x, y) + if field == FLASH { 8.0 } else { 0.0 }
    };
    let rise = |remaster| -> Result<f64, EngineError> {
        let (rendered, _) = render(lit, remaster)?;
        Ok(mean(&rendered[FLASH]) - mean(&rendered[FLASH - 1]))
    };
    let (plain, remastered) = (rise(false)?, rise(true)?);
    assert!(
        remastered >= plain - 1.0,
        "plain {plain} remastered {remastered}"
    );
    Ok(())
}

#[test]
fn a_still_stops_on_the_asked_field_and_repeats_it() -> Result<(), EngineError> {
    let pictures: Vec<_> = (0..FIELDS)
        .map(|field| picture(RECORDED, |x, y| texture(x + field as f64, y)))
        .collect();
    for draft in [false, true] {
        let mut engine = engine(upscaling(true, draft))?;
        let asked = Rational::new(8, 50);
        let mut rendered = Vec::new();
        for frame in interlaced(&pictures) {
            if rendered.last().is_some_and(|&time| time >= asked) {
                break;
            }
            let frames = block_on(engine.process(&frame, frame_period(), Some(asked)))?;
            rendered.extend(frames.iter().map(|frame| frame.time));
        }
        let again = block_on(engine.render_last_again())?;
        assert_eq!(rendered.last(), Some(&asked));
        assert_eq!(again.map(|frame| frame.time), Some(asked));
    }
    Ok(())
}

#[test]
fn what_appears_later_never_shows_in_earlier_fields() -> Result<(), EngineError> {
    let change = 10;
    let (columns, rows) = (120..232usize, 90..198usize);
    let still = |_: usize, x: f64, y: f64| texture(x, y);
    let changing = |field: usize, x: f64, y: f64| {
        let replaced =
            field >= change && columns.contains(&(x as usize)) && rows.contains(&(y as usize));
        if replaced {
            texture(x + 517.0, y + 389.0)
        } else {
            texture(x, y)
        }
    };
    let indices: Vec<_> = rows
        .clone()
        .flat_map(|row| columns.clone().map(move |column| row * SIZE.width + column))
        .collect();
    let mut leaks = Vec::new();
    for remaster in [false, true] {
        let (undisturbed, _) = render(still, remaster)?;
        let (disturbed, _) = render(changing, remaster)?;
        let count = |field: usize| {
            let differs =
                |at: &&usize| disturbed[field][**at].abs_diff(undisturbed[field][**at]) > 8;
            indices.iter().filter(differs).count()
        };
        leaks.push((change - 3..change).map(count).collect::<Vec<_>>());
    }
    for (&plain, &recovered) in leaks[0].iter().zip(&leaks[1]) {
        assert!(recovered < plain + indices.len() / 100, "leaks {leaks:?}");
    }
    Ok(())
}
