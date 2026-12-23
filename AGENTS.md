# Temperline

A native macOS app that turns interlaced standard definition MPEG-2 video, such as Sony Handycam (DCR-PJ5) footage, into smooth 50p or 59.94p `.mp4` files. It deinterlaces on the GPU, sharpens lightly, corrects colour per shot and copies the original sound. The user inserts a card or drops a folder and presses Convert.

This file and the code are the only project documentation for agents. `README.md` is for users. `THIRD_PARTY.md` lists third-party material.

## Hard rules

- Swift 6 language mode, warnings as errors, Apple silicon, macOS 26 or later.
- The released Mac app has no third-party runtime dependencies. The Rust engine and the web app use only the packages listed in `THIRD_PARTY.md`. FFmpeg is a test tool only and is never bundled.
- No third-party code or weights without the owner's approval and an entry in `THIRD_PARTY.md`. NonCommercial, NoDerivatives, research-only and GPL-2.0-only material is never allowed.
- Licence is AGPL-3.0-only. The first line of every source file is the SPDX header. No other comments, except the `// SAFETY:` note and `/// # Safety` section that Rust `unsafe` code must carry.
- No force unwraps or `try!` outside tests. Input files are untrusted: corrupt input must never crash or read out of bounds.
- Confirm Apple APIs against current documentation before first use.
- Every bug fix comes with a test that failed before the fix.
- Report what you ran, what passed, what failed and what you could not test.
- Every change passes three tests. Performant: stays fast and lean on memory. Lean: the user can succeed without knowing it exists, with no new dependency or needless setting. Beautiful: looks at home next to Apple's apps in light, dark, every window size and every state.

## Never break these

- Never modify, overwrite or delete a source file. Output names get ` 2`, ` 3` and so on. Write to a temporary file, verify the finished output, then rename it.
- Never write to a camera card. The only exception is formatting on an explicit request.
- Card formatting is off (`CardFormatAvailability.allowsFormatting`) until a real camera has accepted a card formatted by the Mac. Sony warns that computer formatting can break camera use. Do not turn it on without the owner.
- Before any erase: every recording, photo and other file has a checksum-verified copy on another drive, nothing is new since the import, the drive is external or removable and does not hold the output, and the card identity still matches. Test with fakes or disk images, never a real drive.
- Copy audio packets untouched. Never change channel count, sample rate or gain. If a codec cannot be copied, use a lossless fallback with the same layout.
- Frame rates are exact (50/1 and 60000/1001) using rational time, never floating point. Every field becomes one output frame.
- Keep the source's BT.601 matrix and video range, and tag primaries explicitly. Never pass through 8-bit RGB.
- Interlaced 4:2:0 chroma belongs to its own field. Never upsample chroma from the woven frame.
- `ShotStatistics.brightness` is raw video-range code/255. Convert with `displayed` before any tone decision: black is code 16 there, not 0.
- One colour correction per shot, apart from slow drift (tone and tint, per quarter of the shot) blended over at least 2 seconds. A shot change inside a continuous take is blended the same way; only a real cut between neighbouring frames switches at once. No per-frame colour decisions. Auto Colour must never make a clip worse.
- Sharpen brightness only, after deinterlacing and scaling, without halos.
- Remaster is a per-clip setting, on by default, that also calms colour speckle: chroma only, guided by brightness so real colour edges stay. Each field's chroma is read from that field alone, and neighbouring fields are combined only along measured motion. Never smooth brightness. Remaster also recovers brightness detail when exporting or rendering at full quality: the output is checked against the recorded lines of the current and six neighbouring fields, and corrected only where they agree. Draft playback skips it. The preview's Before side is never remastered.
- Preview and export use the same engine code. The same input gives the same output on the same machine. By default the preview is a draft (source size, single-field deinterlacing) so it renders fast; colour, detail and stabilisation are applied the same way. Full-quality preview is a setting. Export is never a draft. A paused draft preview with Remaster shows a full-quality still; playback stays draft.
- Keep the recording date on output files. Never stamp today's date.

## Architecture

| Path | Owns | May use |
|---|---|---|
| `App/` | SwiftUI views and the `@MainActor @Observable` `AppModel` | All packages |
| `Packages/TemperlineMPEG` | Program stream demuxer, MPEG-2 decoder, audio packets | Nothing |
| `Packages/TemperlineAnalysis` | Field order, output size, Auto Colour decisions | MPEG |
| `Packages/TemperlineEngine` | Metal deinterlacer, colour, scaler, detail | MPEG, Analysis |
| `Packages/TemperlineMedia` | Conversion, queue, governor, preview, card detection, copy and format | MPEG, Analysis, Engine |
| `Packages/TemperlineMonitor` | CPU, GPU and heat readings | Nothing |
| `Packages/TemperlineUpdate` | Update manifest, install, `temperline-release` tool | Nothing |
| `Tools/quality` | Quality and speed measurement, never shipped | Packages |
| `engine/` | Rust engine: `model`, `mpeg`, `analysis`, `colour`, `mp4`, `gpu` (filter orchestration and CPU reference), `metal`, `wgpu`, `core` (analysis and conversion), `encode` (VideoToolbox), `ffi` (C ABI), `wasm`; WGSL and Metal kernels in `engine/shaders` | See `THIRD_PARTY.md` |
| `Packages/TemperlineRust` | Swift wrapper over the C ABI, used only when `TEMPERLINE_RUST_ENGINE=1` | `engine/crates/ffi` |
| `web/` | Temperline Web: static Nuxt interface, worker and WebCodecs encoder | `engine/crates/wasm` |

- Analyses and thumbnails are cached per file and app build (`ClipCache`), so a relaunch analyses nothing.
- Slices are decoded one after another: splitting them across threads cost 20 times the CPU and was slower.
- Clip analysis runs in a short-lived copy of the app (`AnalysisHelper`), so Vision models and decode buffers leave memory when it exits.
- Media logic never goes in `App/`. Views never touch AVFoundation or Metal directly.
- Pipelines apply back-pressure with bounded buffers. Cancellation reaches every stage.
- The batch governor changes timing only, never picture settings, and never decides on GPU % or temperature.
- GPU % and temperature are undocumented readings behind the `UNDOCUMENTED_SENSORS` flag. Hide a reading that is missing or absurd.
- New files under `App/` and package `Sources/` are picked up automatically.

## Product decisions

- One window, no wizard, no project files. Show conclusions, not parameters.
- The settings are few on purpose. Ask before adding one.
- Input is MPEG program stream (`.mpg`, `.mpeg`, `.vob`, `.mod`, `.m2p`) with MPEG-2 SD video. Accepted rasters are 720x576, 704x576, 720x480, 704x480, 352x576 and 352x480.
- Out of scope: HD sources, DV, inverse telecine, disc images, Intel Macs, generative AI, general editing. Basic in and out trimming is in scope.
- Stabilisation is per clip and off by default. It measures shift and tilt per field, smooths the whole path inside a fixed crop, and applies it in one resample in place of scaling. A field that can't be measured is interpolated from its neighbours, never treated as still. Where too few measuring blocks agree, the correction fades out and the footage plays as shot. No mesh, perspective or scale warps: they wobble. The preview's "Before" side is never stabilised.
- All user-facing strings are in the String Catalog, in English and Indonesian.
- Card detection is "Handycam cards only" (`MP_ROOT/###PNV##`) by default. "Any SD card with video" is opt-in and never accepts internal or fixed drives or DVD discs.
- Camera-formatted cards can have no volume UUID (`diskutil` shows all zeros). Their identity is capacity plus the creation time of `MP_ROOT`.
- The only network use is reading the update manifest and downloading a release. The app is not sandboxed, not notarised and has no Developer ID.

## Build and test

Needs the Metal toolchain (`xcodebuild -downloadComponent MetalToolchain`) and FFmpeg for tests. Ask before installing anything.

```sh
for package in TemperlineMonitor TemperlineAnalysis TemperlineMPEG TemperlineUpdate; do
    (cd "Packages/$package" && swift test -c release -Xswiftc -enable-testing)
done
for package in TemperlineEngine TemperlineMedia; do
    (cd "Packages/$package" && xcodebuild test -scheme "$package" -destination 'platform=macOS' \
        -configuration Release ENABLE_TESTABILITY=YES SUPPRESS_WARNINGS=NO)
done
xcodebuild -project Temperline.xcodeproj -scheme Temperline -configuration Release \
    -destination 'platform=macOS' -derivedDataPath build ARCHS=arm64 SUPPRESS_WARNINGS=NO build
```

`swift test` cannot compile the Metal shaders, so Engine and Media need `xcodebuild`. `DVTPlugIn` and `CoreSimulator` messages in its output are noise. Remove `build/` and `.build/` afterwards.

## Rust engine and web app

The Swift engine is what ships and is the reference. The Rust engine must match it. A behaviour fix in one goes into both.

```sh
(cd engine && cargo fmt --all --check && cargo clippy --release --workspace --all-targets -- -D warnings && cargo test --release --workspace)
(cd web && bun install && bun run typecheck && bun test && bun run generate)
./scripts/build-rust.sh && TEMPERLINE_RUST_ENGINE=1 xcodebuild -project Temperline.xcodeproj -scheme Temperline \
    -configuration Release -destination 'platform=macOS,arch=arm64' -derivedDataPath build ARCHS=arm64 SUPPRESS_WARNINGS=NO build
```

The web build needs the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI version pinned in `engine/Cargo.lock`. Measured results are in `docs/RESULTS.md`.

## Releases

Every push to `main` that passes CI publishes a signed release that installed apps update to. Never push without the owner asking. The build number is the commit count, and the app accepts only a higher one. The signing key is the `UPDATE_SIGNING_KEY` repository secret.

## Quality gates

- Detail recovery: `temperline-quality detail <truth.y4m> <interlaced.y4m>` on the four Xiph clips, shrunk and interlaced, must beat the standard path on every upscaled clip, both with default sharpening and in the `-unsharpened` pair, which isolates recovery from the sharpening change. Last result: +0.16 to +0.85 dB unsharpened, +0.08 to +0.66 dB with sharpening, and 7 to 11 points more edge energy.
- Deinterlacer: at least 1.0 dB above `bwdif` in average luma PSNR on the four Xiph clips, never below it on any, at least 10% less flicker, and at least 45 dB on a still test chart. Measure with `Tools/quality`. Last result: +1.31 dB and 13.6% less flicker.
- MPEG-2 decode: average PSNR of at least 50 dB against FFmpeg.
- Speed target on an M4 MacBook Air: 6x real time for PAL to 720p HEVC. Measured about 5x, so the target is not met.
- Memory while converting: under 600 MB for one clip, 1.2 GB in total.

## Not yet verified

- Picture, detail and Auto Colour have not been judged by eye on the owner's footage, and QTGMC has not been compared.
- A real split recording, and sustained speed over 30 minutes.
- AC-3 playback in QuickTime, DaVinci Resolve and Premiere Pro, and preview sound by ear.
- Where the camera stores the recording date. The source file's modification date is used.
- Formatting a card that the camera then accepts.
