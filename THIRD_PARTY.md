# Third-party software and material

No third-party source code, libraries, models or weights are committed to this repository, apart from licence texts.

## Engine, app and web dependencies

The Rust engine (`engine/`) and the web app (`web/`) download these packages at build time. None is committed. The released Mac app statically links the engine with `bitflags`, `block2`, `dispatch2` and the `objc2` family, and ships their licence texts in `App/Resources/ThirdPartyLicenses.txt`.

| Package | Used for | Licence |
|---|---|---|
| `objc2`, `objc2-foundation` | Apple runtime bindings | MIT |
| `objc2-metal`, `objc2-core-foundation`, `objc2-core-media`, `objc2-core-video`, `objc2-video-toolbox`, `dispatch2` | Metal filters and VideoToolbox encoding | Zlib OR Apache-2.0 OR MIT |
| `wgpu`, `naga` (tests only) | WGSL filters on WebGPU, WebGL 2 and Metal | MIT OR Apache-2.0 |
| `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `web-sys` | Browser bindings | MIT OR Apache-2.0 |
| `cbindgen` (build tool, run by `scripts/build-rust.sh`, not linked or shipped) | C header generation | MPL-2.0 |
| `nuxt`, `vue`, `vue-router` | Web interface | MIT |
| `typescript`, `vue-tsc` (build tools) | Type checking | Apache-2.0, MIT |

Their transitive dependencies are pinned in `engine/Cargo.lock` and `web/bun.lock`.

## Developer-only test material

These items are used only on a developer machine or in CI to test and to build quality references. They are never bundled in the app, never committed, and never redistributed by this repository.

| Item | Used for | Source | Handling |
|---|---|---|---|
| FFmpeg | Reference MPEG-2 decoder, generated interlaced test clips, test-tool encodes | [ffmpeg.org](https://ffmpeg.org) (installed with Homebrew) | Installed on the machine or CI runner only. Not linked into or shipped with the app. |
| Xiph test media (`soccer_4cif`, `ice_4cif`, `crew_4cif`, `city_4cif`) | Progressive ground-truth clips for the deinterlacer quality gate | [media.xiph.org](https://media.xiph.org/video/derf/y4m/) | Fetched by `Tools/quality/fetch-media.sh` into `Tools/quality/media/`, verified against `checksums.txt`. Git-ignored. |
| FFmpeg FATE samples (`mpeg2_field_encoding.ts`, `sony-ct3.bs`) | MPEG-2 edge cases | [fate-suite.ffmpeg.org](https://fate-suite.ffmpeg.org/mpeg2/) | Fetched by `Tools/quality/fetch-media.sh` into `Tools/quality/samples/`, verified against `checksums.txt`. Git-ignored. |

Check each source's current licence and terms before any redistribution. Do not add any of these files to the repository, the app bundle or a release.
