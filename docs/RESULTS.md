<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Rust engine and Temperline Web: results

Measured on a MacBook Air M4 (macOS 27.3). Browser figures come from headless Brave on the same Mac. The clips are generated or from the Xiph set, never personal footage.

The Mac app and the web app now both run the Rust engine. The Swift engine packages are gone.

## Gates

| Gate | Result | Status |
|---|---|---|
| MPEG-2 decode against FFmpeg | At least 50 dB average PSNR, checked by the engine tests | Met |
| `wgpu` against the CPU reference | 60 to 95 dB PSNR across 8 cases | Met |
| Deinterlacer, four Xiph clips | +1.62 dB over `bwdif`, never below it, 15% less flicker (mean of the per-clip figures; `crew` alone has 1% more), 62 dB on a still chart | Met |
| Detail recovery, sharpened, 352x288 sources | +0.15 city, +0.25 crew, +0.21 ice, +0.08 soccer (dB) | Met |
| Detail recovery, unsharpened, 352x288 sources | +0.18, +0.34, +0.31, +0.12 (dB) | Met |
| Audio | Copied packets byte-identical | Met |
| Mac speed target, 6x real time for PAL to 720p HEVC | 12x without Remaster, 5.8x with it | Met only without Remaster |
| Memory while converting | About 280 MB peak resident size in the bench | Met |
| Browser speed, 2x real time | 2.9x on a clean clip, 2.1x on a noisy 9 Mbps clip (median, WebGPU) | Met on this Mac |

Detail recovery was also checked at 1.33x, from 528x432 sources. With an area shrink Remaster is 0.10 to 0.50 dB above the standard path. With a Lanczos shrink and sharpening it is 0.07 dB below on `city`, 0.13 dB below on `crew`, level on `ice` and 0.07 dB above on `soccer`.

## Mac speed, Rust against the retired Swift engine

A generated 30-second PAL interlaced clip to 960x720 HEVC Main10, median of five alternating runs:

| Stage | Swift | Rust | Gain |
|---|---|---|---|
| Decode | 1713 fps | 9815 fps | 5.7x |
| Filters | 304 fps | 805 fps | 2.6x |
| Filters with Remaster | 191 fps | 334 fps | 1.7x |
| Encode | about 480 fps | about 880 fps | 1.8x |
| Whole job | 5.16 s | 1.87 s | 2.8x |
| Whole job with Remaster | 8.18 s | 3.75 s | 2.2x |

The goal was 4x for the whole job. It was not reached: the hardware encoder alone takes about 1.67 s on this clip, which caps the job near 3x.

The costs:

- CPU time per job rose from about 2 s to about 5 s, because motion search moved to the CPU.
- Peak resident size rose from 121–209 MB to 255–287 MB.
- The encoder now runs with `PrioritizeEncodingSpeedOverQuality`. File size is within 1.6% and PSNR is 0.1 to 0.28 dB lower.
- Remaster adds less edge energy than before: 4 to 6 points over the standard path, down from 7 to 11.
- The new filters average 0.28 dB above the old ones in the deinterlacer test, but `ice` is 0.40 dB lower.

On the harder `speed.mpg` recipe in `Tools/quality/fetch-media.sh` (60 s, noisy, 9 Mbps) the job takes 4.9 s, or 10.35 s with Remaster.

What made the difference:

1. Motion search runs on the CPU with SIMD on 4 threads, and the GPU does only fusion, correction and scaling. The GPU search pyramid is gone.
2. Remaster was rewritten to do the same work in fewer passes. It still uses six neighbouring fields. Four would be 5 to 10% faster and within 0.05 dB.
3. The decoder and demuxer were optimised.
4. The encoder setting above.

## Browser speed

720p output, Remaster on, five alternating runs on a busy machine. "Earlier" is the previous filter pipeline.

| Path and clip | Earlier best / median | Now best / median |
|---|---|---|
| WebGPU, noisy, 10 s | 5.67 / 5.72 s | 4.07 / 4.81 s |
| WebGPU, `pal-10s.mpg` | 3.62 / 3.86 s | 2.99 / 3.46 s |
| WebGL 2, noisy, 10 s | 11.12 / 11.16 s | 5.20 / 5.25 s |

Motion search runs in the engine worker on one thread with `simd128`, at 2 to 3.3 ms per output frame. The browser encoded 8-bit HEVC on hardware and refused Main10, so the Main10 route has never produced a file.

The whole-clip draft preview of a 10-second clip is ready in about 7 s. A 2-minute clip takes 39 s, with 917 MB peak across all browser processes.

The CPU-only fallback was given a 1-second smoke conversion and its speed was not re-measured.

## Resume

A conversion is checkpointed to OPFS every 10 seconds. Reloading mid-conversion gave 2000 of 2000 identical decoded frames on both WebGPU and WebGL 2.

That is not guaranteed. A resumed conversion feeds the encoder the same pictures as an uninterrupted one, but the encoder may not produce the same video: with the previous pipeline all 750 frames after the resume point of a noisy 25-second clip differed, at 44.3 dB average PSNR.

Resuming decodes from the start of the file up to the checkpoint without filtering those frames. An app update discards unfinished jobs.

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
3. One `wgpu` backend with fragment shaders serves WebGPU and WebGL 2. The Mac has a separate Metal backend.
4. The PRD gates retiring Swift on Rust being faster at every stage. Swift was retired at the owner's request.
5. The repository has not been moved to `apps/mac`.

## Bugs fixed along the way

These were in the Swift engine and are fixed in Rust, each with a test.

- Auto Colour doubled chroma saturation before correcting it. Tint correction is now half as strong as before and needs a check by eye.
- 20-bit and 24-bit LPCM above two channels was grouped wrongly.
- Same-event averaging pulled gamma, contrast and colour gain towards no change.
- Tint was judged against the wrong neutral value, and the shadow zone was measured on raw rather than displayed brightness.
- Thumbnails of 16:9 clips were squeezed to the stored raster shape.

## Camera footage on the Mac

The app analysed 109 clips from a camera card without a crash, at about 520 MB resident. One 18-second 16:9 PAL clip exported as 912 frames at 50p, HEVC Main 10 at 1280x720, with BT.601 tagged and the AC-3 packets byte-identical.

## Not tested

- On the Mac: sound by ear, stabilisation and trimming in the window, and a batch of more than one clip.
- Picture quality of real camera footage judged by eye.
- A real card pulled during a read.
- Safari, Firefox, Android, a real phone or tablet, and a device without a GPU.
- A Vercel deployment, including `crossOriginIsolated` on a preview URL.
- AC-3 playback in QuickTime, DaVinci Resolve and Premiere Pro.
- A 30-minute sustained run.
