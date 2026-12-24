// SPDX-License-Identifier: AGPL-3.0-only

pub mod support;

use support::footage::{PAL, chart};
use support::render::{configuration, mean, pictures, psnr, run};
use temperline_gpu::EngineError;
use temperline_model::ScanType;

#[test]
fn fine_vertical_detail_survives_deinterlacing() -> Result<(), EngineError> {
    let frames = chart(PAL, 4, 0);
    let rendered = pictures(&run(&frames, configuration(PAL, PAL, ScanType::TopFirst))?);
    let measured: Vec<u8> = rendered
        .iter()
        .flat_map(|picture| picture.luma.clone())
        .collect();
    let reference = frames[0].luma.samples.repeat(rendered.len());
    assert_eq!(measured.len(), reference.len());
    let quality = psnr(&measured, &reference);
    assert!(quality >= 45.0, "measured luma PSNR {quality} dB");
    Ok(())
}

#[test]
fn untouched_colour_keeps_mean_levels() -> Result<(), EngineError> {
    let frames = chart(PAL, 4, 0);
    let source = &frames[0];
    for picture in pictures(&run(&frames, configuration(PAL, PAL, ScanType::TopFirst))?) {
        assert!((mean(&picture.luma) - mean(&source.luma.samples)).abs() < 0.5);
        assert!((mean(&picture.cb) - mean(&source.cb.samples)).abs() < 0.5);
        assert!((mean(&picture.cr) - mean(&source.cr.samples)).abs() < 0.5);
    }
    Ok(())
}
