# Third-party software and material

Temperline has no third-party runtime dependencies. No third-party code, libraries, models or weights are bundled in the app or committed to this repository.

## Developer-only test material

These items are used only on a developer machine or in CI to test and to build quality references. They are never bundled in the app, never committed, and never redistributed by this repository.

| Item | Used for | Source | Handling |
|---|---|---|---|
| FFmpeg | Reference MPEG-2 decoder, generated interlaced test clips, test-tool encodes | [ffmpeg.org](https://ffmpeg.org) (installed with Homebrew) | Installed on the machine or CI runner only. Not linked into or shipped with the app. |
| Xiph test media (`soccer_4cif`, `ice_4cif`, `crew_4cif`, `city_4cif`) | Progressive ground-truth clips for the deinterlacer quality gate | [media.xiph.org](https://media.xiph.org/video/derf/y4m/) | Fetched by `Tools/quality/fetch-media.sh` into `Tools/quality/media/`, verified against `checksums.txt`. Git-ignored. |
| FFmpeg FATE samples (`mpeg2_field_encoding.ts`, `sony-ct3.bs`) | MPEG-2 edge cases | [fate-suite.ffmpeg.org](https://fate-suite.ffmpeg.org/mpeg2/) | Fetched by `Tools/quality/fetch-media.sh` into `Tools/quality/samples/`, verified against `checksums.txt`. Git-ignored. |

Check each source's current licence and terms before any redistribution. Do not add any of these files to the repository, the app bundle or a release.
