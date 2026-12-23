<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Rust engine and Temperline Web: results

Measured on a MacBook Air M4 (macOS 27.3). Browser figures come from headless Brave Beta 160 on the same Mac. The clips are generated or from the Xiph set, never personal footage.

## Gates

| Gate | Result | Status |
|---|---|---|
| Decode parity with Swift and FFmpeg | 65 dB PSNR or higher against FFmpeg | Met |
| CPU backend against Metal | Mean difference 0.06 level or less | Met |
| Deinterlacer, four Xiph clips | +1.31 dB over `bwdif`, never below it, 13.7% less flicker in total (`crew` alone has 3.8% more) | Met on average |
| Detail recovery, sharpened | +0.31 city, +0.06 crew, +0.23 ice, +0.20 soccer (dB) | Met |
| Detail recovery, unsharpened | +0.35, +0.19, +0.36, +0.25 (dB) | Met |
| Audio | Copied packets byte-identical | Met |
| Rust faster than Swift on every Mac stage | See below | Not met |
| Browser speed, 2x real time target | See below | Not met |
| Memory while converting | 354 to 401 MB for one clip, under the 600 MB limit | Met |

## Mac speed, Rust against Swift

| Stage | Rust compared with Swift |
|---|---|
| Decode | 6.8x |
| Filters | 1.03x to 1.06x |
| Encode | 1.00x (both use VideoToolbox) |
| Whole job | 1.02x to 1.04x |

Rust uses more memory (354 to 401 MB against 210 to 238 MB). Frames return four calls late, and each output frame is copied twice. Because the whole-job gain is small, the default build still uses the Swift engine. `TEMPERLINE_RUST_ENGINE=1` selects Rust.

The Rust decoder alone runs at 1.4x to 1.9x Swift on one thread and 4x to 10x on eight.

## Browser speed

Five-second PAL clip, frames written per second:

| Path | Frames per second | Multiple of real time at 50p |
|---|---|---|
| WebGPU | about 32 | about 0.6x |
| WebGL 2 | about 24 | about 0.5x |
| CPU | about 1.6 | about 0.03x |

The browser encoded 8-bit HEVC on hardware and refused Main10, so the Main10 route has never produced a file. Pixels are read back to the CPU before `VideoFrame` is built.

Natively, the Rust CPU backend reaches about 31 frames per second at 720p without Remaster and about 7 with it. The `wgpu` backend matches the reference but is about 3.6x slower than the Swift Metal path. It is used only in the browser.

## Resume and device benchmark

A conversion is checkpointed to OPFS every 10 seconds. A 40-second clip reloaded at frame 1201 resumed from frame 1000 and decoded identically to an uninterrupted run. The two files differ by one byte or two per chunk in HEVC side data written by the encoder.

Resuming decodes from the start of the file up to the checkpoint without filtering those frames. An app update discards unfinished jobs. Shared files and 30-second samples cannot be resumed.

The 10-second test in the Device panel ran at 50 to 52 frames per second, 1.0x real time. It is a different, shorter job than the five-second measurement above, so the two numbers are not comparable.

## PRD items marked VERIFY

| Item | Result |
|---|---|
| Zero-copy `VideoFrame` from a GPU canvas | Not adopted. Not measured. |
| `latencyMode: "quality"` | Used in the encoder configuration. Its effect was not measured separately. |
| `bitrateMode: "quantizer"` | Not used. Average bitrate only. |
| Relaxed SIMD | Not used. The build enables `simd128` only. |
| `createComputePipelineAsync` on Safari 26 | Not applicable. The `wgpu` backend uses fragment shaders. Safari was not tested. |
| OPFS `FileSystemSyncAccessHandle` | Works in Brave on the Mac. Safari and the MatePad were not tested. |
| `scheduler.postTask` and `scheduler.yield` | Not used. |
| Web Share Target | Manifest and service worker are in place. Not tested on the MatePad. |
| WASM threads | Not used. The module is built without atomics. |

## Where this differs from the PRD

1. The code is in `engine/` and `web/`, not `packages/` and `apps/`. `packages/` collides with `Packages/` on a case-insensitive disk.
2. The engine is several crates, not one `temperline-core`.
3. One `wgpu` backend with fragment shaders serves WebGPU and WebGL 2. The Mac has a separate Metal backend that keeps the existing kernels.
4. The Swift engine is not retired and the Mac app does not switch to Rust by default, because the speed gate is not met.
5. The repository has not been moved to `apps/mac`.

## Swift bugs found, not fixed here

The PRD keeps the Swift engine as the reference, so these need their own changes.

1. **Auto Colour halves saturated colours.** `Packages/TemperlineAnalysis/.../Colour/ColourSpaces.swift` divides chroma by 112 where the 1.402 coefficients need 224. RGB comes out doubly saturated and the soft clip then pulls it back. Any correction that is not identity turns a test bar of 81/90/240 into 78/108/189. The Rust colour decisions match Swift bit for bit, so they share the behaviour. Fixing it also halves the strength of tint correction, which needs a check by eye.
2. **LPCM above two channels.** `LinearPCM.swift` groups 20-bit and 24-bit samples wrongly, so 5.1 is garbled. The Rust reader groups them correctly.
3. **Same-event averaging.** `SameEventMatching.averageValues` starts from the identity correction, so gamma, contrast and colour gain 1 before averaging.

## Not tested

- Real camera footage, and picture quality judged by eye.
- The Huawei MatePad mini, Safari, Firefox, Android and other tablets.
- A Vercel deployment, including `crossOriginIsolated` on a preview URL.
- AC-3 playback in QuickTime, DaVinci Resolve and Premiere Pro.
- A 30-minute sustained run.
- Conversion on WebGL 2 or CPU in a browser since the checkpoint change.
- A real share from another app, card removal or a full disk in the browser, two tabs at once, and real heat.
- The new `engine` job on GitHub Actions. Its VideoToolbox tests require a hardware encoder, which a virtual runner may not have.
