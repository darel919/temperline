# Temperline

A native macOS app that turns interlaced standard definition MPEG-2 video, such as Sony Handycam (DCR-PJ5) footage, into smooth 50p or 59.94p `.mp4` files. It deinterlaces on the GPU, sharpens lightly, corrects colour per shot and copies the original sound. The user inserts a card or drops a folder and presses Convert.

This file and the code are the only project documentation for agents. `README.md` is for users. `THIRD_PARTY.md` lists third-party material.

## Hard rules

- Swift 6 language mode, warnings as errors, Apple silicon, macOS 26 or later. Rust edition 2024, clippy with `-D warnings`.
- The engine is Rust. The Mac app, the Rust engine and the web app use only the packages listed in `THIRD_PARTY.md`. Every crate linked into the app ships its licence text in `App/Resources/ThirdPartyLicenses.txt`. FFmpeg is a test tool only and is never bundled.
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
- Remaster is a per-clip setting, on by default, that also calms colour speckle: chroma only, guided by brightness so real colour edges stay. Each field's chroma is read from that field alone, and neighbouring fields are combined only along measured motion. At full quality it also averages brightness grain away, only along measured motion and only where neighbouring fields agree. The strength follows the grain, read from the best-matching tenth of the motion search's blocks, and takes the lowest reading among neighbouring fields so a camera flash is not mistaken for grain. Never smooth brightness within one frame. Remaster also recovers brightness detail when exporting or rendering at full quality: the output is checked against the recorded lines of the current and six neighbouring fields, and corrected only where they agree. When the output is larger than the source, the Mac blends in 35% of Apple's on-device 2x upscaler (`VTLowLatencySuperResolutionScaler`), brightness only. If the upscaler is unavailable, Remaster works without it. Draft playback skips all of this except the colour calming. The preview's Before side is never remastered.
- Preview and export use the same engine code. The same input gives the same output on the same machine. By default the preview is a draft (source size, single-field deinterlacing) so it renders fast; colour, detail and stabilisation are applied the same way. Full-quality preview is a setting. Export is never a draft. A paused draft preview with Remaster shows a full-quality still; playback stays draft.
- Keep the recording date on output files. Never stamp today's date.

## Architecture

| Path | Owns | May use |
|---|---|---|
| `App/` | SwiftUI views and the `@MainActor @Observable` `AppModel` | All packages |
| `Packages/TemperlineMedia` | Conversion, queue, governor, preview, card detection, copy and format, shared model types | Rust |
| `Packages/TemperlineRust` | Swift wrapper over the C ABI | `engine/crates/ffi` |
| `Packages/TemperlineMonitor` | CPU, GPU and heat readings | Nothing |
| `Packages/TemperlineUpdate` | Update manifest, install, `temperline-release` tool | Nothing |
| `Tools/quality` | Quality and speed measurement, never shipped | Packages |
| `engine/` | The engine: `model`, `mpeg`, `analysis`, `colour`, `mp4`, `gpu` (filter orchestration, CPU motion search and CPU reference), `metal`, `wgpu`, `core` (analysis, conversion, preview session), `encode` (VideoToolbox), `ffi` (C ABI), `wasm`; WGSL and Metal kernels in `engine/shaders` | See `THIRD_PARTY.md` |
| `web/` | Temperline Web: static Nuxt interface, worker and WebCodecs encoder | `engine/crates/wasm` |

- Analyses and thumbnails are cached per file and app build (`ClipCache`), so a relaunch analyses nothing.
- The upscaler runs on its own thread while the GPU works ahead, so finished pictures wait up to three fields for it (`Restoration::hold`). Asking for it one frame at a time lets the Neural Engine power down and costs three quarters of the speed.
- The first upscaler session of a new app build prepares Apple's model for about 1.2 seconds. A session opened in that time can silently use a worse variant until it closes, so `ScalerSession::start` opens and closes one session before the real one. Do not remove it.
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
- Out of scope: HD sources, DV, inverse telecine, disc images, Intel Macs, general editing, and AI models other than the ones macOS provides. The owner accepts invented detail from Apple's upscaler in Remaster. Basic in and out trimming is in scope.
- Stabilisation is per clip and off by default. It measures shift and tilt per field, smooths the whole path inside a fixed crop, and applies it in one resample in place of scaling. A field that can't be measured is interpolated from its neighbours, never treated as still. Where too few measuring blocks agree, the correction fades out and the footage plays as shot. No mesh, perspective or scale warps: they wobble. The preview's "Before" side is never stabilised.
- All user-facing strings are in the String Catalog, in English and Indonesian.
- Card detection is "Handycam cards only" (`MP_ROOT/###PNV##`) by default. "Any SD card with video" is opt-in and never accepts internal or fixed drives or DVD discs.
- Camera-formatted cards can have no volume UUID (`diskutil` shows all zeros). Their identity is capacity plus the creation time of `MP_ROOT`.
- The only network use is reading the update manifest and downloading a release. The app is not sandboxed, not notarised and has no Developer ID.

## Build and test

Needs Rust, the Metal toolchain (`xcodebuild -downloadComponent MetalToolchain`) and FFmpeg for tests. Ask before installing anything.

```sh
(cd engine && cargo fmt --all --check && cargo clippy --release --workspace --all-targets -- -D warnings && cargo test --release --workspace)
./scripts/build-rust.sh
for package in TemperlineMonitor TemperlineRust TemperlineUpdate; do
    (cd "Packages/$package" && swift test -c release -Xswiftc -enable-testing)
done
(cd Packages/TemperlineMedia && xcodebuild test -scheme TemperlineMedia -destination 'platform=macOS' \
    -configuration Release ENABLE_TESTABILITY=YES SUPPRESS_WARNINGS=NO)
xcodebuild -project Temperline.xcodeproj -scheme Temperline -configuration Release \
    -destination 'platform=macOS,arch=arm64' -derivedDataPath build ARCHS=arm64 SUPPRESS_WARNINGS=NO build
(cd web && bun install && bun run typecheck && bun test && bun run generate)
```

`scripts/build-rust.sh` runs as a build phase of the app. Swift package tests need it run first. `DVTPlugIn` and `CoreSimulator` messages in `xcodebuild` output are noise. Remove `build/` and `.build/` afterwards.

The web build needs the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI version pinned in `engine/Cargo.lock`. Measured results are in `docs/RESULTS.md`.

## Releases

Every push to `main` that passes CI publishes a signed release that installed apps update to. Never push without the owner asking. The build number is the commit count, and the app accepts only a higher one. The signing key is the `UPDATE_SIGNING_KEY` repository secret.

## Quality gates

- Detail recovery: `temperline-quality detail <truth.y4m> <interlaced.y4m>` on the four Xiph clips, shrunk and interlaced, must beat the standard path on every upscaled clip, both with default sharpening and in the `-unsharpened` pair, which isolates recovery from the sharpening change. The gate clips are the Xiph clips scaled to 352x288 with Lanczos, then `tinterlace`. Last result: +0.10 to +0.57 dB unsharpened, +0.02 to +0.48 dB with sharpening, and 1 to 8 points more edge energy. At 1.33x from a Lanczos shrink Remaster is up to 0.53 dB below standard with sharpening and 0.08 dB below without, while VMAF is 3 to 4 points higher. Tune the brightness steadying on clean, normal and heavy grain together: a fixed strong setting erased thin wires in `soccer`, and a fixed gentle one left heavy grain almost untouched.
- Deinterlacer: at least 1.0 dB above `bwdif` in average luma PSNR on the four Xiph clips, never below it on any, at least 10% less flicker, and at least 45 dB on a still test chart. Measure with `Tools/quality`. Last result: +1.87 dB, about 21% less flicker, and the still chart test passes.
- Deinterlacing with grain over fine still detail is a known fault: noise above the stillness limits sends static areas through motion blending, which garbles small text.
- MPEG-2 decode: average PSNR of at least 50 dB against FFmpeg.
- Speed target on an M4 MacBook Air: 6x real time for PAL to 720p HEVC. Last result on the noisy `speed.mpg` clip: about 7.5x with Remaster (8 s for 60 s, idle machine) and 12x without. On a machine in heavy use it took 12 s. Compare versions only in alternating pairs: single runs vary by half.
- Memory while converting: under 600 MB for one clip, 1.2 GB in total. Last result: about 400 MB peak with Remaster.

## Not yet verified

- With the Rust engine on the Mac: sound by ear, stabilisation and trimming in the window, and a batch of more than one clip. Analysis of 109 camera clips, preview, playback and one export with copied AC-3 have been checked.
- A report that the window resizes abruptly while being dragged. Synthetic drags across two displays did not reproduce it.
- The owner has not judged the new Remaster. Stills from six of their clips were checked by the agent, not motion. Auto Colour has not been judged by eye, and QTGMC has not been compared.
- A real split recording, and sustained speed over 30 minutes.
- AC-3 playback in QuickTime, DaVinci Resolve and Premiere Pro, and preview sound by ear.
- Where the camera stores the recording date. The source file's modification date is used.
- Formatting a card that the camera then accepts.
