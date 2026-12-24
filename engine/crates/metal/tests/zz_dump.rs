// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(target_os = "macos")]

#[path = "../../wgpu/tests/support/mod.rs"]
mod support;

use support::{case, engine, frames, render, upscaled};
use temperline_gpu::{DetailLevel, EngineError};
use temperline_metal::MetalBackend;

#[test]
fn dump() -> Result<(), EngineError> {
    let directory = std::env::var("DUMP").expect("DUMP");
    let mut cases = vec![
        case("deinterlace", |_| {}),
        case("scaled", upscaled),
        case("remaster", |c| {
            upscaled(c);
            c.remaster = true;
        }),
        case("tenbit", |c| {
            upscaled(c);
            c.ten_bit = true;
            c.detail = DetailLevel::Crisp;
        }),
        case("draft", |c| c.draft = true),
        case("graded", upscaled),
        case("stabilised", upscaled),
    ];
    cases[5].graded = true;
    cases[6].stabilised = true;
    for case in cases {
        let out = render(&mut engine(MetalBackend::new()?, &case)?, &frames(16))?;
        let luma: Vec<u8> = out.iter().flat_map(|f| f.luma.clone()).collect();
        let chroma: Vec<u8> = out.iter().flat_map(|f| f.chroma.clone()).collect();
        let kind = if case.configuration.ten_bit {
            "10"
        } else {
            "8"
        };
        std::fs::write(format!("{directory}/{}.y{kind}", case.name), luma).expect("write");
        std::fs::write(format!("{directory}/{}.c{kind}", case.name), chroma).expect("write");
    }
    Ok(())
}
