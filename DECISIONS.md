# Decisions

Reference Mac: MacBook Air M4, 16 GB, macOS 27.3, Xcode 27.3.

## [VERIFY] results

| Item (PRD section) | Result |
|---|---|
| Where the DCR-PJ5 stores the recording date (5.6) | Not testable: no camera footage available. The source file's modification date is used. |
| Camera folder structure on the card (5.10) | Not testable: no DCR-PJ5 card available. Detection follows the folder list in the PRD. |
| GPU % from IOKit `PerformanceStatistics` (5.9) | Returns values on the reference Mac. Undocumented, so it sits behind the `UNDOCUMENTED_SENSORS` build flag. |
| Temperature from the private HID sensor interface (5.9) | Returns values on the reference Mac. Same build flag. |
| Formatting a card the camera accepts (5.10) | Not tested. No spare card or camera. Tests use fakes, and no real drive has been formatted. Do not rely on card formatting until this is done. |
| `AVVideoQualityKey` for HEVC and H.264 (6.5) | Honoured by both. HEVC 0.5 gives about 5 Mb/s on test content, H.264 0.62 about 9 to 10 Mb/s. |
| AC-3 and Layer II copied into `.mp4` (6.6) | Packets come out byte-identical. Playback in QuickTime Player and import into Resolve and Premiere Pro are not tested. |
| Metal toolchain is a separate download (7.6) | Yes. Install it with `xcodebuild -downloadComponent MetalToolchain`. |
| Preview sound through AudioToolbox (9) | Not tested by ear. |
| `2x-NomosUni_span_multijpg` on owner clips (7.7) | Not tested. No AI detail model is shipped. |

## Deviations from the PRD

| PRD says | Built instead | Reason |
|---|---|---|
| Offer to format the card (5.10) | The button is hidden; the app says to format in the camera | The PRD ships it only after the camera test passes. Set `allowsFormatting` to turn it on. |
| Preview draws into a `CAMetalLayer` | `AVSampleBufferRenderSynchronizer` with sample buffer renderers | The system keeps picture and sound in sync. |
| Stop for approval after M2 and M4 | Work continued | The build request asked for the whole PRD without stopping. The owner still needs to judge picture and colour. |
| Engine speed of at least 6x real time | About 234 to 284 frames per second at 704x576 to 1280x720, roughly 5x | The target is not met. |
| Kernels shared with C++ | Metal only | No second consumer exists. |
| Person segmentation as a colour hint | Not used | Face detection and scene classification cover the current rules. |

## Choices the PRD left open

- Encoder settings use constant quality with no bitrate cap, and a keyframe at least every 0.5 seconds.
- The comb check threshold is 0.15. At 0.03 it lowered measured quality.

## Quality against bwdif

Four 66-frame Xiph clips (city, crew, ice, soccer), each interlaced top field first and bottom field first.

| Clip | Temperline PSNR / flicker | bwdif PSNR / flicker |
|---|---|---|
| city | 32.69 / 8.41 | 31.74 / 9.36 |
| crew | 39.73 / 3.87 | 39.72 / 3.73 |
| ice | 41.28 / 3.11 | 39.73 / 3.73 |
| soccer | 36.61 / 5.44 | 33.89 / 7.31 |

Average gain is 1.31 dB (gate: 1.0 dB) and flicker is 13.6% lower (gate: 10%). Reproduce with `Tools/quality`.

The still test chart passes the 45 dB gate. Pixels that are identical across neighbouring fields are woven directly.

## Checked by running the app

With a generated 20-second PAL clip: import, preview playback, first-run folder prompt, conversion to HEVC (Main10, 960x720, 50 fps, 1000 frames, AC-3 copied), queue restore after relaunch, dark and light appearance, Indonesian at 860x560.

Not exercised in the running app: drag and drop, folder import, split recordings, card copy and direct conversion, eject, the monitor popover, notifications, quitting during a conversion.

## Not tested

- The owner's own clips, including a real split recording.
- QTGMC comparison (VapourSynth is not installed).
- Blind tests for Auto Colour and Detail, and Auto Colour on real footage.
- Sustained speed over 30 minutes, and an 8 GB M1.
- Notarisation. No paid developer account is configured.

## Releases and updates (23 December 2026)

The owner asked for automatic releases and an updater. This replaces the "no network" and "no updater in v1" lines in PRD sections 3 and 11. The only network use is reading the update manifest and downloading a release.

- Own updater, about 200 lines, because third-party runtime dependencies (Sparkle) are not allowed.
- The manifest is signed with Ed25519. The app accepts only a higher build number, which is the commit count on `main`.
- Accepted risk: the manifest has no expiry. Someone able to replace release assets could offer an older signed build that is still newer than the installed one.
- Not notarised and not Developer ID signed: no paid developer account is configured.
