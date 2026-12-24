<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Rust engine and Temperline Web: results

Measured on a MacBook Air M4 (macOS 27.3). Browser figures come from headless Brave on the same Mac. The clips are generated or from the Xiph set, never personal footage.

The Mac app and the web app now both run the Rust engine. The Swift engine packages are gone.

## Gates

| Gate | Result | Status |
|---|---|---|
| MPEG-2 decode against FFmpeg | At least 50 dB average PSNR, checked by the engine tests | Met |
| `wgpu` against the CPU reference | 60 to 95 dB PSNR across 8 cases | Met |
| Deinterlacer, four Xiph clips | +1.87 dB over `bwdif`, never below it (lowest clip +0.89 dB), 21% less flicker, still chart test passes | Met |
| Detail recovery, sharpened, 352x288 sources | +0.06 city, +0.14 crew, +0.48 ice, +0.02 soccer (dB) | Met |
| Detail recovery, unsharpened, 352x288 sources | +0.10, +0.36, +0.57, +0.11 (dB) | Met |
| Audio | Copied packets byte-identical | Met |
| Mac speed target, 6x real time for PAL to 720p HEVC | 12x without Remaster, about 7.5x with it | Met on an idle machine |
| Memory while converting | About 400 MB peak footprint with Remaster | Met |
| Browser speed, 2x real time | 2.9x on a clean clip, 2.1x on a noisy 9 Mbps clip (median, WebGPU) | Met on this Mac |

Detail recovery was also checked at 1.33x, from 528x432 sources. With an area shrink Remaster is 0.10 to 0.50 dB above the standard path. With a Lanczos shrink and sharpening it is 0.07 dB below on `city`, 0.13 dB below on `crew`, level on `ice` and 0.07 dB above on `soccer`. Those are the figures before the change below. After it, the Lanczos results are 0.26, 0.53, 0.06 and 0.02 dB below with sharpening. Without sharpening they are 0.08 and 0.04 dB below, then 0.46 and 0.27 dB above.

## Remaster: grain removal and Apple's upscaler

Remaster was hard to tell from the standard picture. At full quality it now averages brightness grain along measured motion, and sharpens three times as strongly as it did, because there is less grain to amplify. On the Mac it also blends in 35% of macOS's own 2x upscaler.

Averages against the original picture, measured on the Mac. The simulated clips are eight public 720p clips reduced to 720x576 interlaced with added grain and MPEG-2 compression, then converted to 1280x720. The Xiph rows are four clips at 1.33x with no added grain.

| Clips | Remaster | VMAF | VMAF-NEG | Luma PSNR | Flicker | Line pattern |
|---|---|---|---|---|---|---|
| No added grain | off | 87.62 | 80.04 | 32.52 dB | 5.38 | 1.17 |
| No added grain | previous | 89.07 | 80.20 | 32.52 dB | 5.36 | 1.33 |
| No added grain | new | 90.09 | 80.48 | 32.41 dB | 5.30 | 0.99 |
| Normal grain | off | 85.56 | 78.47 | 32.09 dB | 5.71 | 1.54 |
| Normal grain | previous | 87.04 | 78.75 | 32.07 dB | 5.70 | 1.77 |
| Normal grain | new | 88.80 | 79.39 | 32.16 dB | 5.45 | 1.09 |
| Medium grain | off | 80.96 | 74.56 | 31.08 dB | 6.45 | 2.19 |
| Medium grain | previous | 82.14 | 74.85 | 30.99 dB | 6.51 | 2.52 |
| Medium grain | new | 84.73 | 76.34 | 31.49 dB | 5.84 | 1.35 |
| Heavy grain | off | 75.74 | 69.90 | 29.70 dB | 7.59 | 3.23 |
| Heavy grain | previous | 76.42 | 69.93 | 29.50 dB | 7.78 | 3.67 |
| Heavy grain | new | 80.87 | 73.53 | 30.84 dB | 6.16 | 1.67 |
| Xiph | off | 87.88 | 85.80 | 34.36 dB |  |  |
| Xiph | previous | 90.40 | 87.07 | 34.33 dB |  |  |
| Xiph | new | 91.48 | 87.26 | 34.16 dB |  |  |

VMAF rose over the previous Remaster on every clip at every grain level, 36 of 36.

The strength of the grain removal follows the measured grain. A fixed gentle setting scored 77.99 VMAF on heavy grain, against 80.87 now.

- `speed.mpg` takes about 8 s on an idle machine, with the new Remaster (7.8 to 8.4 s) and with the previous one (8.0 s). On a machine in heavy use both slowed down, to medians of 12.0 s and 11.2 s over 15 alternating pairs.
- Peak footprint rose from about 340 MB to about 400 MB.
- The first conversion after installing a new build takes about 1.3 s longer, while macOS prepares the upscaler.
- Several sessions opening during that preparation could get a worse upscaler: 12 of 120 did. After opening a throwaway session first, 0 of 108 did, and 0 of 42 cold launches of the engine. No automated test covers this, because it needs a freshly signed program each time.
- The browser version has the same grain removal and sharpening, but not the upscaler. In a native run of its engine on this Mac, Remaster ran at 191 to 207 fps, against 167 to 196 fps for the previous version. It was not timed in a browser.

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
2. Remaster was rewritten to do the same work in fewer passes. It still uses six neighbouring fields. Four would be faster, but a later test measured a loss of 0.30 dB.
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

## Lines in moving areas, and export quality

A camera clip filmed from a car had fine horizontal lines wherever the scenery moved fast. The deinterlacer borrowed lines from neighbouring fields whose brightness did not match the current field. It now matches them before blending. The draft preview never showed this, because it uses one field.

The HEVC quality setting rose from 0.6 to 0.65. On that clip VMAF against a near-lossless encode went from 96.3 to 97.9, and the file from 12.7 to 18.3 MB, against a 22.9 MB source. The speed tables above were measured before this change.

Still open: with grain over fine still detail, such as a timestamp in a test pattern, static areas are treated as moving and small text is garbled. Widening the stillness limits by the measured grain fixed the text but cost 0.37 dB on the deinterlacer gate, so it was not used.

## Not tested

- On the Mac: sound by ear, stabilisation and trimming in the window, and a batch of more than one clip.
- Picture quality of real camera footage judged by eye.
- A real card pulled during a read.
- Safari, Firefox, Android, a real phone or tablet, and a device without a GPU.
- A Vercel deployment, including `crossOriginIsolated` on a preview URL.
- AC-3 playback in QuickTime, DaVinci Resolve and Premiere Pro.
- A 30-minute sustained run.
