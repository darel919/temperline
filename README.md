# Temperline

Interlaced in. Smooth out.

Temperline is a macOS app that turns interlaced standard definition MPEG-2 video, such as Handycam footage, into smooth 50p or 59.94p `.mp4` files. It deinterlaces on the GPU, sharpens lightly, corrects colour per shot and copies the original sound. The engine is written in Rust and is shared with [Temperline Web](#temperline-web-experimental), a browser version.

## Status

This is an early build. It has mostly been run with generated clips and public test clips, and only briefly with footage from a real camera.

- Conversion to HEVC and H.264 works, with byte-identical audio.
- Card formatting is switched off until it has been tested with a real camera. Format cards in the camera.
- On an M4 MacBook Air a noisy PAL test clip converts to 720p HEVC at about 12 times real time without Remaster and about 7.5 times with it.
- On the Rust engine the Mac app has analysed a camera card, previewed its clips and exported one with byte-identical audio. Sound has not been checked by ear.
- Picture and colour have not been judged by eye on real footage.

![Main window with the before and after preview](docs/screenshots/main-window/dark.png)

Generated test pattern, not camera footage.

## Requirements

- An Apple silicon Mac with macOS 26 or later
- Xcode 26 or later
- The Metal toolchain: `xcodebuild -downloadComponent MetalToolchain`
- [Rust](https://rustup.rs), which the app build calls through `scripts/build-rust.sh`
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

For shaky footage, select a clip and turn on Stabilise in the inspector. Temperline measures the camera's movement, smooths it and crops the edges to hide the correction. A higher strength is steadier and crops more; at low strength it trims only the edges and leaves the larger movements in. Night footage keeps the motion blur the camera recorded. It is off by default, starts at 15% strength in the Mac app and the web version, and never changes the original.

## Remaster

Remaster, on by default in the inspector, combines neighbouring frames to calm colour speckle, remove grain and bring back fine detail. The grainier the clip, the more it removes. When the output is larger than the source, the Mac app also blends in the AI upscaler built into macOS for crisper edges. The upscaler runs on the Mac and can add detail the camera did not record. These improvements show in exports and in a paused preview, not during playback. Converting with Remaster takes longer.

## Releases and updates

Every push to `main` that passes CI publishes a disk image named `Temperline-<version>-<date>-<commit>.dmg` on the [releases page](https://github.com/darel919/temperline/releases).

The app is not notarised, so macOS blocks the first launch of a downloaded copy. Allow it in System Settings > Privacy & Security. macOS may ask again for folder access after an update, because each ad hoc build has a new signature.

Temperline checks for a newer release when it opens (you can turn this off in Settings) and from the menu with Check for Updates. It installs only a download whose manifest is signed with the project's update key and whose size and SHA-256 match. The private key is the `UPDATE_SIGNING_KEY` repository secret. If it is lost, generate a new one with `temperline-release keygen`, replace `TemperlineUpdateKey` in `App/Resources/Info.plist`, and install that release by hand.

## Test

```sh
(cd engine && cargo test --release --workspace)
./scripts/build-rust.sh
for package in TemperlineMonitor TemperlineRust TemperlineUpdate; do
    (cd "Packages/$package" && swift test -c release -Xswiftc -enable-testing)
done
(cd Packages/TemperlineMedia && xcodebuild test -scheme TemperlineMedia -destination 'platform=macOS' \
    -configuration Release ENABLE_TESTABILITY=YES SUPPRESS_WARNINGS=NO)
(cd web && bun install && bun test)
```

To measure quality against FFmpeg's `bwdif`, fetch the test media first:

```sh
sh Tools/quality/fetch-media.sh
./scripts/build-rust.sh
cd Tools/quality
swift run -c release temperline-quality score media/*.y4m
```

Measured results are in [docs/RESULTS.md](docs/RESULTS.md).

## Layout

| Path | Contents |
|---|---|
| `App/` | SwiftUI app |
| `Packages/TemperlineMedia` | Conversion, queue, preview, card import |
| `Packages/TemperlineRust` | Swift wrapper over the engine's C interface |
| `Packages/TemperlineMonitor` | System load readings |
| `Packages/TemperlineUpdate` | Update manifest and install |
| `Tools/quality` | Quality and speed measurement |
| `engine/` | Rust engine: demuxer, MPEG-2 decoder, analysis, colour, filters, MP4 writer |
| `web/` | Temperline Web |

## Temperline Web (experimental)

`web/` runs the same engine in the browser, compiled to WebAssembly, with WebGPU, WebGL 2 or the CPU doing the filtering and WebCodecs doing the encoding. Videos are converted on your device and are not uploaded. It has been run in Brave on an Apple M4 with generated clips only, not on a tablet, not in Safari and not deployed.

![Temperline Web converting a queue](docs/screenshots/temperline-web/desktop-dark.png)

Generated test pattern, not camera footage.

To try it locally, install Rust, Bun and the `wasm-bindgen` CLI version named in `engine/Cargo.lock`, then:

```sh
cd web && bun install && bun run dev
```

## Licence

[AGPL-3.0-only](LICENSE).
