# Temperline

Interlaced in. Smooth out.

Temperline is a macOS app that turns interlaced standard definition MPEG-2 video, such as Handycam footage, into smooth 50p or 59.94p `.mp4` files. It deinterlaces on the GPU, sharpens lightly, corrects colour per shot and copies the original sound.

## Status

This is an early build. It has been run with generated clips and public test clips, never with footage from a real camera.

- Conversion to HEVC and H.264 works, with byte-identical audio.
- Card formatting is switched off until it has been tested with a real camera. Format cards in the camera.
- Speed is about 5 times real time on an M4 MacBook Air. The target is 6.
- Picture and colour have not been judged by eye on real footage.

![Main window with the before and after preview](docs/screenshots/main-window/dark.png)

Generated test pattern, not camera footage.

## Requirements

- An Apple silicon Mac with macOS 26 or later
- Xcode 26 or later
- The Metal toolchain: `xcodebuild -downloadComponent MetalToolchain`
- FFmpeg, only to run the tests

## Build

```sh
xcodebuild -project Temperline.xcodeproj -scheme Temperline -configuration Release -derivedDataPath build SUPPRESS_WARNINGS=NO build
open build/Build/Products/Release/Temperline.app
```

The build is signed ad hoc and not notarised.

## Card detection

By default Temperline reacts only to Handycam cards (`MP_ROOT/###PNV##`). Settings, Cards, Detect can widen this to any removable card that holds SD MPEG video in any folder.

## Trimming

Select a clip, move to the first frame you want and press I, then move to the last one and press O. Only that range is converted, with the matching audio. The original file is not changed. ⌘I opens the import dialog.

## Stabilisation

For shaky footage, select a clip and turn on Stabilise in the inspector. Temperline measures the camera's movement, smooths it and crops the edges to hide the correction. A higher strength is steadier and crops more; at low strength it trims only the edges and leaves the larger movements in. Night footage keeps the motion blur the camera recorded. It is off by default and never changes the original.

## Remaster

Remaster, on by default in the inspector, combines neighbouring frames to calm colour speckle and bring back fine detail. Detail shows in exports and in a paused preview, not during playback. Converting with it takes about 1.6 times as long.

## Releases and updates

Every push to `main` that passes CI publishes a disk image named `Temperline-<version>-<date>-<commit>.dmg` on the [releases page](https://github.com/darel919/temperline/releases).

The app is not notarised, so macOS blocks the first launch of a downloaded copy. Allow it in System Settings > Privacy & Security. macOS may ask again for folder access after an update, because each ad hoc build has a new signature.

Temperline checks for a newer release when it opens (you can turn this off in Settings) and from the menu with Check for Updates. It installs only a download whose manifest is signed with the project's update key and whose size and SHA-256 match. The private key is the `UPDATE_SIGNING_KEY` repository secret. If it is lost, generate a new one with `temperline-release keygen`, replace `TemperlineUpdateKey` in `App/Resources/Info.plist`, and install that release by hand.

## Test

```sh
for package in TemperlineMonitor TemperlineAnalysis TemperlineMPEG; do
    (cd "Packages/$package" && swift test -c release -Xswiftc -enable-testing)
done
for package in TemperlineEngine TemperlineMedia; do
    (cd "Packages/$package" && xcodebuild test -scheme "$package" -destination 'platform=macOS' \
        -configuration Release ENABLE_TESTABILITY=YES SUPPRESS_WARNINGS=NO)
done
```

To measure quality against FFmpeg's `bwdif`, fetch the test media first:

```sh
sh Tools/quality/fetch-media.sh
cd Tools/quality
swift run -c release temperline-quality score media/*.y4m
```

## Layout

| Path | Contents |
|---|---|
| `App/` | SwiftUI app |
| `Packages/TemperlineMPEG` | Program stream demuxer, MPEG-2 decoder, audio |
| `Packages/TemperlineAnalysis` | Field order, output size, colour decisions |
| `Packages/TemperlineEngine` | Metal deinterlacer and scaler |
| `Packages/TemperlineMedia` | Conversion, queue, preview, card import |
| `Packages/TemperlineMonitor` | System load readings |
| `Tools/quality` | Quality and speed measurement |
| `engine/` | Rust engine, used by the web app and by an opt-in Mac build |
| `web/` | Temperline Web |

## Temperline Web (experimental)

`web/` is a browser version that runs a Rust port of the engine. Footage stays on the device. It has been run in Brave on an Apple M4 with generated clips only, not on a tablet, not in Safari and not deployed. To try it locally, install Rust, Bun and the `wasm-bindgen` CLI version named in `engine/Cargo.lock`, then:

```sh
cd web && bun install && bun run dev
```

## Licence

[AGPL-3.0-only](LICENSE).
