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
| Browser speed, 2x real time target | 2.2x on the Device panel clip, 1.7x on a noisy 9 Mbps clip | Not met on the noisy clip |
| Memory while converting | Under 300 MB peak resident size in the bench, under the 600 MB limit | Met |

## Mac speed, Rust against Swift

`temperline-quality` bench on a generated 30-second PAL interlaced clip, median of three runs, `TEMPERLINE_RUST_ENGINE` unset against `=1`:

| Stage | Swift | Rust | Rust compared with Swift |
|---|---|---|---|
| Decode | 1547 fps | 7529 fps | 4.9x |
| Filters | 304 fps | 330 fps | 1.08x |
| Filters with Remaster | 191 fps | 203 fps | 1.06x |
| Encode | 479 fps | 481 fps | 1.00x (both use VideoToolbox) |
| Whole job | 5.19 s | 4.80 s | 1.08x |
| Whole job with Remaster | 8.14 s | 7.66 s | 1.06x |

Encode cannot be meaningfully faster while both engines call the same hardware encoder, so the gate of faster on every stage is not met. Rust uses more memory: peak resident size for the job was 236 to 276 MB against 139 to 235 MB. Frames return several calls late, and each output frame is copied twice. Because the whole-job gain is small, the default build still uses the Swift engine. `TEMPERLINE_RUST_ENGINE=1` selects Rust.

Two changes were made for speed:

1. The parallel decoder uses at most 4 threads instead of 8. Peak footprint of `examples/convert` on a noisy 10 s clip went from 345 MB to 310 MB with no change in job time.
2. The Rust copy of the Metal motion search skips repeated seeds and no longer recomputes the winning block, with identical decoded output. The Swift kernel was not changed.

## Browser speed

WebGPU and WebGL 2, 720p output, Remaster on. Wall time runs from pressing Convert to the finished file. "Earlier" is the same page built from the previous engine, measured in the same session. The noisy clips are the `speed.mpg` recipe in `Tools/quality/fetch-media.sh`, cut to 5 and 10 seconds.

| Path and clip | Earlier | Now | Frames per second now | Multiple of real time at 50p |
|---|---|---|---|---|
| WebGPU, noisy, 10 s | 15.3 s | 5.9 s | 84 | 1.7x |
| WebGPU, noisy, 5 s | 7.6 s | 3.1 s | 81 | 1.6x |
| WebGPU, `pal-10s.mpg`, 10 s | 9.5 s | 4.6 s | 108 | 2.2x |
| WebGL 2, noisy, 5 s | 9.5 s | 6.5 s | 38 | 0.8x |
| CPU, not re-measured | | | about 1.6 | about 0.03x |

The decoded output matched the earlier build frame for frame in all of the WebGPU and WebGL 2 runs compared (noisy 5 s on both, `pal-10s.mpg` on WebGPU, noisy 10 s on WebGPU), and the audio packets matched.

Where the time went and what changed:

1. The engine waited for each frame's GPU readback before decoding the next. It now keeps 3 frames in flight. On `pal-10s.mpg` this alone took 9.7 s to 7.9 s. Going to 5 frames changed nothing, so the GPU is now the limit.
2. The motion search and fusion shaders chose a texture inside their per-sample loops. They now choose it once outside, and the search skips candidates it has already measured. Natively on `wgpu` this is 16.8 to 14.5 ms per output frame; in the browser the gain is much larger (`pal-10s.mpg` 7.9 s to 4.6 s).

On the noisy 10 s clip the engine worker spends about 0.6 s of the 5.9 s blocked on the video encoder. Reaching 100 fps there needs about 16% less time per frame, and most of the remaining GPU time is the motion search and fusion themselves.

The browser encoded 8-bit HEVC on hardware and refused Main10, so the Main10 route has never produced a file. Pixels are read back to the CPU before `VideoFrame` is built.

Natively, the Rust CPU backend reaches about 31 frames per second at 720p without Remaster and about 7 with it. The `wgpu` backend matches the reference. It was about 3.6x slower than the Swift Metal path before the changes above, and that ratio was not re-measured. It is used only in the browser.

## Resume and device benchmark

A conversion is checkpointed to OPFS every 10 seconds. A 40-second clip reloaded at frame 1201 resumed from frame 1000 and decoded identically to an uninterrupted run. The two files differ by one byte or two per chunk in HEVC side data written by the encoder.

Resuming decodes from the start of the file up to the checkpoint without filtering those frames. An app update discards unfinished jobs. Shared files and 30-second samples cannot be resumed.

The 10-second test in the Device panel ran at 50 to 52 frames per second before the changes above. It was not run again from the panel; the same file converted from the queue is the `pal-10s.mpg` row.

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
- Conversion on CPU in a browser since the checkpoint change.
- A real share from another app, card removal or a full disk in the browser, two tabs at once, and real heat.
