// SPDX-License-Identifier: AGPL-3.0-only

use std::env;
use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

const SHADERS: &str = "../../shaders/metal";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={SHADERS}");
    if env::var("CARGO_CFG_TARGET_OS")? != "macos" {
        return Ok(());
    }
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(SHADERS)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "metal")
        {
            sources.push(path);
        }
    }
    sources.sort();
    let library = PathBuf::from(env::var("OUT_DIR")?).join("temperline.metallib");
    let status = Command::new("xcrun")
        .args([
            "-sdk",
            "macosx",
            "metal",
            "-mmacosx-version-min=26.0",
            "-Werror",
        ])
        .arg("-o")
        .arg(&library)
        .args(&sources)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err("the Metal shaders did not compile".into())
    }
}
