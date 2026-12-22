# Temperline: Product Requirements Document

**Temperline turns interlaced SD camcorder footage into smooth, slightly sharper, gently colour-corrected progressive video. Insert the camcorder's card, press Convert.**

| | |
|---|---|
| Owner | Darrell |
| Version | 1.9 draft, 22 December 2026 |
| Licence | GNU AGPL v3 (`AGPL-3.0-only`), see 11.1 |
| Audience | Coding agents (LLMs) building the app, and the owner reviewing their work |
| Platform | macOS 26 or later, Apple silicon. Owner runs macOS 27.3 |
| Stack | Swift 6 language mode, SwiftUI, Metal, AVFoundation, VideoToolbox, AudioToolbox |
| Third-party runtime dependencies | None |

## 0. How agents must use this document

1. **Work one milestone at a time** (section 14). Do not start the next until every exit criterion passes and the owner has approved.
2. **MUST** is a requirement. **SHOULD** is the default; deviating needs a written reason. **MAY** is optional.
3. **Never invent an API.** Before using an Apple API you have not used in this repo, open its current page on developer.apple.com. Appending `.md` to a documentation URL often returns plain text. If you cannot confirm it, say so.
4. **Items marked [VERIFY] are assumptions.** Test them on a real Mac and record the result in `DECISIONS.md` before building on them.
5. **Never claim something works unless you ran it.** Report the command and its output. If you have no Mac, say which parts are untested.
6. **Do not add features, settings or dependencies that are not listed here.** Propose them in `DECISIONS.md`.
7. **Do not weaken a test to make it pass.** Fix the code, or explain why the test is wrong and wait.
8. **Write original code by default.** Work from published standards, papers and section 7. Third-party code or model weights may be used only under the rules in 11.1, and only after the owner approves it in `DECISIONS.md`. Never copy code silently, and never present translated code as original.

## 1. Problem

The owner has PAL Handycam footage: 720×576, 25 interlaced frames per second, stored as MPEG-2 `.MPG` files. Each frame holds two fields captured 1/50 s apart. On a progressive screen, motion shows comb lines. Careless conversion also throws away half of the motion.

The current workflow is documented in [the owner's blog post](https://darelisme.my.id/notes/read/deinterlace-video-interlaced-anda-dengan-qtgmc-avisynth). It gives excellent results but needs Windows, AviSynth+, about ten plugins, a hand-written script, AvsPmod and VirtualDub2.

| Manual step today | In Temperline |
|---|---|
| Install AviSynth+, plugins and FFTW DLLs | Nothing to install |
| Guess `AssumeBFF()` or `AssumeTFF()`, watch for jitter, swap | Detected, with an override |
| `ConvertToYV12()` for some sources | Handled internally |
| `QTGMC(preset="Slower", EdiThreads=6)` and thread tuning | One engine, no presets, no thread settings |
| `Spline64Resize(1024,576)` worked out by hand | Correct shape applied automatically |
| Export through VirtualDub2, one script per file | Built-in batch queue |

### Reference camera: Sony DCR-PJ5

| Fact | Value | Consequence |
|---|---|---|
| Video | MPEG-2 program stream | Reader in section 9 is the P0 path |
| Audio | Dolby Digital (AC-3), 2 channels | Copied untouched (6.6) |
| Signal | The [manual we found](https://manualslib.mx/manual/88789/Sony-Handycam-Dcr-Pj5.html?page=48) covers the NTSC version; the owner's blog describes PAL footage | Read the standard from each file, never from the camera model |
| Look | Owner reports soft picture and slightly dull colour | Detail (7.7) and Auto Colour (7.8) |

The file format does not reliably identify the camera, so corrections MUST come from measuring the picture. There is no camera-specific preset.

### Existing alternative

[VapourBox](https://github.com/StuartCameronCode/VapourBox) is a GPL-3.0 Mac app that wraps VapourSynth, QTGMC and FFmpeg, and it supports batch. It downloads its processing components on first launch and covers a broad range of restoration work.

Temperline is worth building because it is the opposite: one job, native, no downloads, no scripts. It MUST NOT grow into a general restoration suite.

## 2. Name

**Temperline.** One word, chosen by the owner.

- **Temp:** QTGMC is based on a script called **TempGaussMC**. "Temp" is for *temporal*, the core of the technique.
- **Temper:** the heat treatment that makes metal tougher, which suits an engine written in Metal.
- **Line:** the scan lines that interlaced video is made of, and that the app restores.

A quick web search found no app or product with this exact name. Check trademarks, domains and the App Store before a public release.

Bundle identifier: `id.my.darelisme.temperline`. Tagline: *Interlaced in. Smooth out.*

## 3. Goals and non-goals

### Goals, in priority order

1. **Correct.** Right field order, frame rate, shape, colour and audio sync, with no user input.
2. **Beautiful output.** Clean, a little crisper and livelier than the tape, and never processed-looking. Deinterlacing clearly better than bwdif, and close enough to QTGMC that the owner would retire the Windows workflow.
3. **Effortless.** Insert the card, answer one question, press Convert. Or drop a folder and press Convert.
4. **Fast.** Much faster than real time on the reference Mac, a MacBook Air M4.
5. **Lean.** App under 15 MB. No helper processes, no network access.

### Non-goals for v1

- DV tapes and `.dv`, `.avi`, `.mov` or `.mp4` input. The owner has none, and leaving them out keeps the app small
- HD sources (AVCHD, HDV), inverse telecine, VHS repair
- Upscaling beyond 1080p, frame interpolation, generative AI that invents detail or faces
- Full colour grading (curves, wheels, LUT import, masks), noise-reduction controls, trimming, general joining (parts of one split recording are the only exception, 5.6)
- Capturing from a camera or tape
- Disc images, encrypted DVDs
- iOS, Intel Macs, plugins, scripting, a command-line product

### The three tests

Every change must pass all three. If one fails, cut or redo the feature.

1. **Performant.** Does it stay inside the budgets in section 12, measured on the reference Mac after it has warmed up?
2. **Lean.** Can the user succeed without knowing it exists? Does it avoid a new dependency, setting or screen? Prefer deleting code to adding options.
3. **Beautiful.** Would it look at home next to Apple's own apps, in light and dark, at every window size, in every state including errors and empty?

## 4. Supported input

| Priority | Container | Video | Audio | Reader |
|---|---|---|---|---|
| **P0** | `.mpg` `.mpeg` `.vob` `.mod` `.m2p` (MPEG program stream) | MPEG-2 Main Profile @ Main Level, 4:2:0 | AC-3, LPCM, MPEG-1 Layer II | Temperline's own demuxer and decoder |

**Why Temperline decodes MPEG-2 itself:** it is the owner's main format, and Apple's handling of MPEG-2 program streams through `AVAssetReader` is not something we have been able to confirm. An own decoder is deterministic, also exposes the per-picture field flags, and can be tested without a Mac. SD MPEG-2 is a small, frozen standard (ISO/IEC 13818-2).

Accept rasters of 720×576, 704×576, 720×480, 704×480, 352×576 and 352×480. Anything else MUST show "Temperline only handles standard-definition video", never a crash or a silent bad file.

## 5. User experience

### 5.1 Principles

- One window. No wizard, no onboarding, no project files.
- Show conclusions, not parameters: "PAL · 16:9 · top field first", never "bottom_field_first=0".
- **Beauty comes from restraint:** generous spacing on an 8-point grid, at most three text sizes per view, one accent colour, and one prominent button (Convert).
- Motion explains change: rows slide in, progress glides, the divider tracks the pointer exactly. Nothing lasts longer than 300 ms or loops for decoration.
- Numbers use monospaced digits so they never jitter.
- System components, SF Pro, SF Symbols, semantic colours. The video is the most colourful thing on screen.
- Standard toolbars, sidebars and sheets pick up the current macOS appearance by themselves. Do not imitate glass with custom blurs.

### App icon

One idea: horizontal scan lines on the left that become a smooth, solid form on the right, in warm tempered-steel colours (straw, bronze, blue). No camera, film strip or play button. Make it with Icon Composer, and check it at 16 pt.

### 5.2 Window layout

Minimum 860×560 pt, default 1080×700 pt.

```text
┌──────────────────────────────────────────────────────────────┐
│ ● ● ●  Temperline    CPU 31%  GPU 74%  Cool    [+] [Inspector] │
├───────────────────┬──────────────────────────────────────────┤
│ ▣ Lebaran 2008    │                                          │
│   4:12 · PAL 16:9 │        Before      ┃      After          │
│ ▣ Bandung trip    │                    ◂▸                    │
│   ▓▓▓▓▓░░░ 62%    │                    ┃                     │
│ ▣ Graduation      │                                          │
│   ✓ Done          │                                          │
│                   ├──────────────────────────────────────────┤
│                   │  ▶  ───────●──────────────────  01:24    │
├───────────────────┴──────────────────────────────────────────┤
│ HEVC ▾   720p ▾   To: Movies/Temperline ▾          [ Convert 3 ] │
└──────────────────────────────────────────────────────────────┘
```

### 5.3 States

| State | Behaviour |
|---|---|
| Empty | A single centred area: "Insert your Handycam card", and below it "or drop files here" with a "Choose Files…" button. No sidebar or bottom bar. |
| Card found | The import sheet opens (5.10). |
| Analysing | Row appears immediately with the file name and a small spinner. Target: under 1 s per file on an SSD. |
| Ready | Row shows thumbnail, name, duration, standard and shape. |
| Converting | Each running row shows progress; several may run at once (8.4). A paused row says why. Bottom bar shows overall progress, time remaining and Stop. Browsing and previewing other clips still works. |
| Done | Checkmark. Double-click opens the result. Context menu has Show in Finder. |
| Failed | One plain sentence saying what happened, plus Retry. The rest of the queue continues. |
| Already progressive | Labelled "Already progressive". Converted without deinterlacing, at the original frame rate. |

### 5.4 Interaction

- Drop files or folders anywhere in the window or on the Dock icon, or use File > Import Folder… (⇧⌘O). Folders are searched recursively. Duplicates and unsupported files are ignored, with one summary line: "42 clips added, 3 files skipped".
- **Before/After:** draggable divider, before on the left. The before side shows both fields woven together with no colour or detail changes. Works while playing.
- **Live preview:** see 5.8.
- Clips may be added while converting. Rows can be reordered or removed.
- Quitting during a conversion asks for confirmation. Partial output is deleted.
- When the queue finishes in the background, post one notification.

| Shortcut | Action |
|---|---|
| ⌘O | Add files |
| ⇧⌘O | Import a folder |
| ⌘↩ | Convert |
| ⌘. | Stop |
| Space | Play or pause preview |
| ← → | Step one output frame |
| ⌫ | Remove selected clips |
| ⌥⌘I | Show or hide inspector |

### 5.5 Settings: this is the complete list

Bottom bar, applied to the whole queue and remembered:

| Setting | Options | Default |
|---|---|---|
| Format | HEVC (.mp4), H.264 (.mp4) | HEVC |
| Size | Original, 720p, 1080p | 720p |
| Detail | Off, Natural, Crisp | Natural |
| Destination | One output folder, chosen by the user and remembered | Asked once, suggesting `~/Movies/Temperline` |

Inspector, per clip:

| Setting | Options | Default |
|---|---|---|
| Field order | Automatic, Top first, Bottom first | Automatic, showing the detected value |
| Shape | Automatic, 4:3, 16:9 | Automatic, showing the detected value |
| Auto Colour | On, Off | On |
| Amount | 0 to 150% | 100% |
| Brightness, Contrast, Warmth, Colour | −100 to +100, on top of Auto Colour | 0 |

The colour section also shows a small live histogram: brightness plus red, green and blue, with the original as a faint outline behind the result. Double-clicking a slider resets it. "Copy colour to selected clips" applies the adjustments to others.

The inspector also lists read-only facts: source size, frame rate, audio, output size and output frame rate.

### 5.6 Output files

- Everything goes into the one chosen output folder. When a folder was imported, its subfolder structure is recreated inside.
- Re-importing the same folder marks clips already present in the output folder as "Already converted" and leaves them out unless the user ticks them. If the output folder sits inside the imported one, never scan it as input.
- Name: `<original name>.mp4` or `.mov`. If it exists, append ` 2`, ` 3` and so on. **Never overwrite, never modify the source.**
- Write to a temporary file on the destination volume, then rename on success.
- **Keep the recording date.** Family archives are sorted by it. Set the output's file dates and embed a creation date in the video's metadata, so that Photos and Finder both sort correctly.
  - Take the date from inside the recording or its companion file if one exists [VERIFY what the DCR-PJ5 writes], otherwise from the source file's modification date. Never use today's date.
  - If the date is implausible (a camera clock reset to its factory date, for example), keep it but show a small notice.
- **Check before saying Done.** Reopen the finished file and confirm frame count, duration, size, colour tags and audio channels against what was expected. Only then rename it and show the checkmark. The user may delete the original on the strength of that checkmark.
- Check that the folder is reachable and has enough free space before starting. Pause the queue with a clear message if it runs out.

- **Estimate first.** Next to Convert, show the expected total size and time for the queue, refined as it runs.

#### Split recordings

Camcorders cut long recordings into files of about 2 GB, because of the memory card's file system. This is [a known problem with camcorder `.MPG` files](https://forum.videohelp.com/showthread.php?p=2561468).

- Detect consecutive files that are parts of one recording: same format, neighbouring names, near-full size, and timestamps or dates that continue.
- Show them as one row, "3 parts, 42:10", which exports as **one continuous file**. Right-click offers "Separate".
- Deinterlacing, colour and sound carry across the join with no gap, repeated frame or colour jump. If frames are really missing at the join, say so.
- Only join when the evidence is clear. When unsure, keep the files separate. This is not a general joining feature.

#### Surviving interruptions

- The queue, per-clip settings and finished items are saved, and restored after quitting, a crash or a restart.
- An interrupted clip starts again from its beginning. Leftover temporary files are cleaned up at launch.
- If the output drive or card is disconnected, pause and wait for it. Do not mark every remaining clip as failed.

### 5.7 Accessibility and language

- Every control has a VoiceOver label. The divider is adjustable by keyboard.
- Respect Reduce Motion, Increase Contrast and both appearances.
- All strings in a String Catalog. Ship English and Indonesian.

### 5.8 Live preview

- Plays the selected clip **in real time through the full engine**: deinterlacing, detail and colour, with sound. Not a pre-rendered loop and not a simplified version.
- Any change to a setting shows on the next displayed frame, playing or paused.
- Audio is the master clock. If the Mac cannot keep up, drop display frames and show a small "Preview reduced" label. Never slow the sound, and never reduce export quality.
- While converting, the preview can also show **the frame being exported right now**, at up to 10 updates per second, at almost no extra cost. Choosing another clip returns to normal preview.
- When preview and export compete for the GPU, the preview gets priority while playing and gives it back when paused.
- Draw with a `CAMetalLayer`, colour-managed from the BT.601 source to the display.

### 5.9 System monitor

A compact readout in the toolbar. Click it for a popover with a 60-second graph and conversion speed ("212 fps, 4.2× real time").

| Reading | Source | Status |
|---|---|---|
| CPU % | Mach host processor statistics | Public |
| Memory used by Temperline | Mach task information | Public |
| Heat: Cool, Warm, Hot, Critical | [`ProcessInfo.thermalState`](https://developer.apple.com/documentation/foundation/processinfo/thermalstate-swift.property) | Public. Always shown |
| GPU % | `PerformanceStatistics` in the IOKit registry | Undocumented [VERIFY] |
| Temperature in °C | Private HID sensor interface | Undocumented [VERIFY] |

- **Apple offers no supported way to read chip temperature in degrees.** Existing monitors use private interfaces, and [macOS 27 already broke some of them](https://raw.githubusercontent.com/vladkens/macmon/main/readme.md).
- Keep both undocumented readings in one small file, looked up at run time, behind a build flag. If a reading is missing or implausible (outside 10 to 120 °C), hide it. Never show a made-up number, never crash.
- Compile them out of any App Store build.
- Sample once per second, only while visible. The monitor itself MUST use under 1% CPU.
- The popover also shows how many clips are converting and why: "2 clips at once", "1 clip, Mac is hot". The rules are in 8.4.

### 5.10 Card import

**This is the main way in.** With Temperline open, inserting a Handycam card should feel as natural as plugging a camera into Photos.

#### Detecting the card

- Listen for [`NSWorkspace.didMountNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/didmountnotification), and also check volumes that are already connected when the app opens. The camcorder connected by USB counts as a card.
- Sony standard-definition camcorders use the folders below ([example from a Sony manual](https://www.manualslib.com/manual/943631/Sony-Dcr-Sr220.html?page=125)). [VERIFY on the DCR-PJ5]

```text
MP_ROOT/
└── 101PNV01/          number goes up when a folder is full
    ├── M2U00001.MPG   split at 2 GB
    └── M2U00002.MPG
```

- Confirm by reading the start of one or two files: MPEG-2, standard definition. The folder name alone is not enough.
- Not a Handycam card: do nothing, silently. `AVCHD` folder only: do nothing in v1.
- macOS asks once for permission to read removable drives. Explain why through [`NSRemovableVolumesUsageDescription`](https://developer.apple.com/documentation/bundleresources/information-property-list/nsremovablevolumesusagedescription). If refused, "Choose Files…" still works, and one line explains how to allow it.

#### The one question

A sheet slides down by itself:

```text
┌────────────────────────────────────────────────────────┐
│  Handycam card found                                   │
│  24 recordings · 1 h 52 min · 3 to 17 August 2012      │
│                                                        │
│  Name    [ Handycam 2012-08-03 to 2012-08-17        ]  │
│  Save in [ Movies/Temperline                      ▾ ]  │
│                                                        │
│  ◉ Copy to this Mac first            needs 7.4 GB      │
│    Keeps your originals safe. You can remove the card  │
│    as soon as copying finishes.                        │
│  ○ Convert straight from the card    no extra space    │
│    Keep the card inserted until everything is done.    │
│                                                        │
│  ☐ Remember this option                                │
│                                                        │
│                         [ Not Now ]  [ Continue ]      │
└────────────────────────────────────────────────────────┘
```

- The name is suggested from the recording dates and is already selected, so typing replaces it. If dates are missing or implausible, suggest "Handycam" plus today's date.
- "Copy first" is preselected because old cards fail, and it makes an archive. If space is short, preselect the other option and say why.
- **Remember this option** (unticked by default) saves the choice and the location. Next time the sheet is skipped: import begins by itself with the suggested name, and a banner says "Copying 6 new recordings to Movies/Temperline", with Change and Stop.
  - Show the sheet anyway if the remembered choice cannot work, for example when there is not enough space or the folder is missing.
  - Settings has "Ask what to do when a card is inserted" to undo it. Holding Option while inserting the card also shows the sheet.
  - It covers importing only. **It never applies to formatting a card.**
- Without the tick, still preselect the last choice and location.
- After Continue, clips appear in the queue as they become available, ready to preview. The user presses Convert when happy.
- The sheet never covers a running conversion. New clips simply join the queue.

#### Folder layout

```text
Movies/Temperline/Handycam 2012-08-03 to 2012-08-17/
├── Originals/     only with "Copy first", exact copies
└── Converted/
```

For card imports, this folder replaces the Destination in 5.5.

#### Copying

- Copy the `.MPG` files with their dates, plus any companion files found in M0. Photos on the card are left alone.
- **Verify every file:** compute a checksum while reading, then read the copy back and compare. Retry once, then mark that clip "Couldn't be copied" and continue.
- Write under a temporary name, then rename. An interrupted copy resumes with the files that are missing.
- Preview and conversion may start on a clip as soon as its copy is verified.
- When all are done: "Everything is copied. You can remove the card", with an Eject button. This appears even while conversion continues.

#### Converting straight from the card

- Read from the card at most two clips at a time, since many cards slow down with parallel reading.
- If the card is removed, pause and show "Insert the card to continue". Recognise the same card by its volume identifier, and resume by itself.
- Offer Eject when the last clip has been converted and checked.

#### Safety rules

- During import and conversion, **never write to, rename or delete anything on the card.** The only exception is formatting, below, on the user's explicit request.
- Remember which recordings were already imported, by card, name, size and date. Next time, preselect only the new ones: "6 new recordings, 24 already imported".

#### Offer to format the card

When every clip from the card is converted and has passed its check, show a card in the window, not a pop-up:

> **All 24 recordings are safe on this Mac.** Format the card so it's ready to use again?
> [ Keep Card As It Is ]  [ Format Card… ]

This is the only thing Temperline does that cannot be undone, so it is offered **only if all of these are true**, checked again at the moment of the click:

1. Every recording on the card has a **verified copy of the original** on another drive, and that copy still exists with a matching checksum. A converted file does not count as a copy.
2. Nothing failed, was skipped, or was added since the import.
3. **Photos and any other files on the card are copied too.** Formatting erases them as well. If there are any, say "The card also has 12 photos" and offer to copy them first.
4. It is the same card, by volume identifier, and it is removable or external. Never an internal drive, never a drive that holds the output folder.

| Situation | Offer |
|---|---|
| Copied to the Mac first | "Format Card…" as above |
| Converted straight from the card | "Copy the originals first, then format." The originals exist nowhere else |
| Any condition fails | No format button. Say what is missing |

**Confirmation.** A second step names the card, its size and what will be erased: "Format NO NAME (8 GB)? This erases 24 recordings and 12 photos from the card. This can't be undone." Cancel is the default button. Suggest a second backup in one line, because the Mac would then hold the only copy of the originals.

**How to format.** Sony manuals for similar camcorders warn: [do not format the card with a computer, as the camcorder may not work correctly](https://www.manualsdir.com/manuals/446324/sony-hdr-ax2000.html?page=98). So:

- In M0, test on a **spare card** with no footage: format it on the Mac with the same file system and partition style, then record, play back and re-import on the DCR-PJ5. [VERIFY, including which macOS interface can format a volume]
- If the camera accepts it every time, ship "Format Card…".
- If not, replace the button with "Eject, then format in the camera", with short steps for the DCR-PJ5. The camera's own format is always the safest choice, so mention it in either case.
- Work out the disk to format from the mounted volume just before formatting. Never store or reuse a device name, since these change between insertions.
- Afterwards: "Card formatted. You can remove it", with Eject.

## 6. Video rules

These are where converters usually go wrong. Each MUST have a test.

### 6.1 Field order

1. MPEG-2: read `top_field_first` on every picture. It is authoritative unless rule 3 contradicts it.
2. If the flag is missing or changes back and forth within a clip, rely on rule 3.
3. Verify against content. Sample at least 24 frame pairs across the clip, skipping static ones. `T` and `B` are the top and bottom fields, and `D` is the mean absolute difference after interpolating both to a common line grid:
   - `a = D(T[n], B[n+1])` and `b = D(B[n], T[n+1])`
   - Top first makes `b` smaller. Bottom first makes `a` smaller.
   - `D(T[n], B[n])` far below both, with `a ≈ b`, means progressive.
4. If content disagrees with the flag with high confidence, use the content and say so in the inspector. If confidence is low, keep the flag.

### 6.2 Frame rate and timing

- 25i becomes exactly **50p**. 30000/1001i becomes exactly **60000/1001p**. Use rational time (`CMTime`), never floating point.
- Every field becomes one output frame. No field is dropped or duplicated.
- Audio offset comes from the first *displayed* video timestamp, not the first in the file. MPEG-2 stores frames out of display order.
- Leading B-pictures that reference a missing GOP are dropped, and the start time is adjusted.
- Handle timestamp resets mid-file. Sync error MUST stay under 20 ms at the end of a 60-minute clip.
- If `repeat_first_field` appears, treat the clip as unsupported film-style material and say so.

### 6.3 Shape and size

SD pixels are not square. Output always uses square pixels.

| Source | Original | 720p | 1080p |
|---|---|---|---|
| PAL 4:3 | 768×576 | 960×720 | 1440×1080 |
| PAL 16:9 | 1024×576 | 1280×720 | 1920×1080 |
| NTSC 4:3 | 720×540 | 960×720 | 1440×1080 |
| NTSC 16:9 | 960×540 | 1280×720 | 1920×1080 |

- Read the shape from the MPEG-2 sequence header or from container metadata.
- 720p is the default: a modest 1.25× vertical enlargement for PAL that gives the detail stage room to work.
- PAL at Original size keeps all 576 lines at their own positions and only stretches horizontally.
- 704-wide sources use the same output sizes in v1.
- Scale with Spline64, or Lanczos with at least 3 lobes, once, after deinterlacing.

### 6.4 Colour

- Stay in Y′CbCr floating point from decode to encode. The only exception is Auto Colour (7.8), applied once per frame, in floating point, at full chroma resolution. Never pass through 8-bit RGB.
- With Auto Colour off, Detail off and all sliders at zero, average colour MUST match the source within 0.5 levels.
- Keep the source's BT.601 matrix, video range. Do not convert to BT.709.
- Tag output explicitly: PAL primaries EBU 3213, NTSC primaries SMPTE C, transfer BT.709, matrix BT.601.
- Process in 16-bit float. Dither when reducing to 8 bits.
- **Interlaced 4:2:0 chroma belongs to its own field.** Deinterlace each chroma plane as a 288-line (PAL) interlaced picture. Never upsample chroma from the woven frame, as that causes chroma combing.

### 6.5 Encoding

| Format | Pixel format | Rate control |
|---|---|---|
| HEVC Main10, `hvc1` | 10-bit 4:2:0 | Constant quality. Target average 4 to 6 Mb/s at 720p50 (about 1.8 to 2.7 GB per hour) |
| H.264 High | 8-bit 4:2:0 | Constant quality; comparable to x264 CRF 18 to 20. Expected average 8 to 12 Mb/s at 720p50 (about 3.6 to 5.4 GB per hour) |

**Encoder: Apple's, built into macOS.** Not FFmpeg, and not written by us.

| Job | Done by |
|---|---|
| Read `.MPG` and decode MPEG-2 | Temperline (section 9) |
| Deinterlace, colour, detail | Temperline, in Metal |
| **Encode H.264 and HEVC** | **VideoToolbox**, on the Mac's media engine where available |
| Copy from the card | Temperline (5.10) |
| Write `.mp4` | `AVAssetWriter` |
| FFmpeg | Developer testing only. Never bundled |

- Writing our own encoder would take years and lose to Apple's hardware. Bundling FFmpeg would add size and break the "no third-party dependencies" rule.
- **Accepted trade-off:** at the same file size, x264 and x265 at slow settings usually look slightly better than a hardware encoder. Temperline spends a little more bitrate instead. The untouched originals remain the archive.
- Confirm that hardware is really used, with [`UsingHardwareAcceleratedVideoEncoder`](https://developer.apple.com/documentation/videotoolbox/kvtcompressionpropertykey_usinghardwareacceleratedvideoencoder). If it is not, show a lower speed estimate.
- Use [`Quality`](https://developer.apple.com/documentation/videotoolbox/kvtcompressionpropertykey_quality) for constant quality. Apple describes it as honoured by *some* encoders, so test HEVC and H.264 [VERIFY]. Otherwise set an average bitrate and record the choice.

**No ProRes.** The source is SD MPEG-2 at about 9 Mb/s. Good HEVC or H.264 keeps everything visible, and an M4 decodes both in hardware, so ProRes would only make files several times larger.

**Made to be edited too.** Watching and editing are the same file:

- Place a keyframe at least every half second, so scrubbing and cutting feel immediate.
- Constant frame rate, exact timestamps, standard colour tags, square pixels.
- Test in M3 with the owner's editing apps, **DaVinci Resolve and Premiere Pro**: picture, frame rate, colour, shape, scrubbing **and sound**.

**Find the right size in M3.** The bitrates above are estimates, not measurements. Encode five of the owner's clips (static, handheld, foliage, faces, noisy night) with the hardware encoder at average rates of 3, 4, 5, 6 and 8 Mb/s. Compare them blind with a near-lossless version, then choose the **smallest setting where nobody sees a difference**.

- The original's 9 Mb/s is MPEG-2, a much less efficient codec. It is **not** a target for HEVC. Aim for files clearly smaller than the original, around half to two thirds of its size.
- Limit the average to about 8 Mb/s for HEVC, so that noise in dark clips does not inflate files.

### 6.6 Audio: copy, do not convert

**The original audio data goes into the output file untouched**, whatever the video format. The channel count never changes: no downmix, no upmix, no resampling, no gain.

1. **Copy (default).** AC-3, MPEG Layer II and PCM packets are written as they are, using `AVAssetWriterInput` with nil output settings. MP4 needs a source format hint, as [Apple documents](https://developer.apple.com/documentation/avfoundation/avassetwriterinput/init(mediatype:outputsettings:)). [VERIFY AC-3 and Layer II in `.mp4`, and playback in QuickTime Player]
2. **Change container.** If a codec can be copied into `.mov` but not `.mp4`, write `.mov` for that clip and say so.
3. **Lossless repack.** DVD LPCM is big-endian with its own header. Rewrap it as standard PCM with identical sample values.
4. **Convert (last resort).** Only if 1 to 3 are impossible: Apple Lossless with the **same channel count, layout and sample rate**. Show "Audio converted losslessly" on the clip.

**Check sound in Resolve and Premiere, early.** Dolby Digital should work in both on the Mac, but reports conflict:

| App | Official position | Doubt |
|---|---|---|
| DaVinci Resolve | [Lists AC-3 on macOS](https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_21_Supported_Codec_List.pdf) | Some users report silent clips |
| Premiere Pro | [Uses the decoder in macOS](https://helpx.adobe.com/vn_vi/x-productkb/multi/dolby-end-of-support.html) | Some Mac users report no sound |

In **M0**, make a small HEVC `.mp4` with sound copied from one of the owner's clips (FFmpeg is fine for this test), and import it into both apps. If either is silent, propose this to the owner: the same picture in a `.mov`, with the sound decoded once to uncompressed PCM at the **same channel count, layout and sample rate**. Do not build that before the test shows it is needed.

- Place packets at their true timestamps. Drop only whole packets that end before the first video frame.
- The inspector states the outcome: "Dolby Digital 2.0, 48 kHz, copied".
- Decoding is needed only for preview sound.

## 7. The picture engine

Deinterlacing is the heart of the product, followed by light detail and colour stages. The deinterlacer is an original algorithm in the spirit of QTGMC, designed for the GPU.

### 7.1 Principle

For each output frame, half of the lines are real and half are missing. The neighbouring fields recorded those missing lines 1/50 s earlier or later, only shifted by motion. Temperline finds the motion, fetches the real lines, and falls back to careful spatial interpolation where motion cannot be trusted.

### 7.2 Pipeline per output frame

| Stage | Input | Output | Design |
|---|---|---|---|
| 1. Split | Decoded frame | Two fields | Keep each line at its true position |
| 2. Spatial guess | One field | Full frame | Edge-directed interpolation: test shifts of ±3 px along the edge, 4-tap vertical filter, clamp to neighbours. Chroma: vertical cubic |
| 3. Motion source | Spatial guesses | Smoothed luma, 4-level pyramid | Blur away the up-and-down shimmer of alternating fields so it is not mistaken for motion |
| 4. Motion search | Pyramids of field `n` and `n±1, ±2, ±3` | One vector per 8×8 block | Coarse to fine, 16×16 overlapped window, neighbour candidates, quarter-pixel refinement |
| 5. Fusion, pass 1 | Vectors, spatial guesses | First estimate | Weighted average of motion-compensated samples plus the spatial guess |
| 6. Fusion, pass 2 | First estimates | Refined frame | Repeat 3 to 5, using pass 1 results as references |
| 7. Finish | Refined frame | Output frame | Gentle temporal stabilisation, comb safety check, colour (7.8), scale and detail (7.7), dither |

### 7.3 Fusion weights

Each sample from a neighbouring field is weighted by the product of:

- **Match quality:** falls off steeply as the block error and the local 3-pixel error on known lines increase.
- **Realness:** highest where the motion lands on a real line of the reference, lowest halfway between, where the reference was itself guessed. This is the most important idea in the design.
- **Overlap window:** blends the four nearest block vectors so that no block edges show.
- **Distance:** nearer fields count more.

The spatial guess always takes part with a small weight, so untrusted areas degrade to a clean spatial result, never to combs or ghosts.

### 7.4 Rules

- Real lines pass through unchanged up to stage 7. Stage 7 MAY adjust them slightly, only where the motion match is strong.
- Detect scene cuts and never fuse across one. Clip ends use only the fields that exist.
- No user-facing quality presets.
- The same input MUST give the same output on the same machine.

### 7.5 Evidence so far

A small CPU prototype of stages 2 to 6 (luma only, untuned, two passes) was run on one 704×576 clip with a known 60p original. It was interlaced artificially and 64 frames were scored.

| Method | PSNR, higher is better | Flicker error, lower is better |
|---|---|---|
| Spatial guess only | 31.31 dB | 9.78 |
| bwdif | 33.93 dB | 7.27 |
| **Prototype, pass 1** | 33.80 dB | 7.34 |
| **Prototype, pass 2** | **35.00 dB** | **6.40** |

What this shows: the approach beats a strong conventional deinterlacer on a hard sports clip, and the second pass is essential.
What it does not show: how it compares with QTGMC, which has **not** been measured, or how it behaves on other clips. Milestone 2 must answer both.

Flicker error is the RMS of the frame-to-frame change in (output − original), on a 0 to 255 scale.

### 7.6 Metal implementation

- Compute kernels on `half`/`float` data, one command buffer per output frame, with 2 to 3 frames in flight.
- Allocate every buffer and texture up front. No allocation per frame.
- Move frames through `CVPixelBuffer`, IOSurface and `CVMetalTextureCache` where possible to avoid copies.
- Cache pyramids and spatial guesses in a ring. Each is computed once and used by several output frames.
- Write kernels in plain, C++-compatible Metal so the maths can also be compiled for CPU unit tests.
- Since Xcode 26 the Metal toolchain may be a separate download [VERIFY]. Document the setup command in the README.

### 7.7 Detail: a little sharper

The goal is to lose the softness, not to fake HD. Two causes are treated: enlargement blur, and the camera's own softness.

- Order: deinterlace, stabilise, colour, scale, sharpen, dither. Never sharpen before deinterlacing, as that amplifies combs.
- Sharpen **brightness only**, using two radii: one near 1 source pixel for fine texture, one near 2 for edges.
- **No halos:** clamp each result to the local minimum and maximum of its neighbourhood, plus a small tolerance.
- **No boosted noise:** estimate noise per shot, leave anything below it alone, and reduce strength in dark areas and around MPEG blocks.
- Natural is the default and should be noticed only when compared with Off. Crisp is about 1.8× as strong.

#### AI detail: evaluated, optional, never the default

We reviewed [Video-Enhancer](https://github.com/ErynVornTechnologies/Video-Enhancer) (MIT, October 2026), which turns old tapes into 1080p with a small neural network.

| Part of it | Use in Temperline? |
|---|---|
| Application code | **No.** Python, PyTorch with CUDA, and FFmpeg. Its README requires Windows and an NVIDIA GPU |
| Deinterlacing | **No.** It uses bwdif, which Temperline's design already beat in our small test (7.5). Its README calls QTGMC the gold standard |
| Audio restoration | **No.** Conflicts with copying audio untouched (6.6) |
| Default model weights (2xLiveActionV1) | **No.** CC-BY-NC-SA. The non-commercial term cannot be combined with AGPL |
| **SPAN network design** | **Candidate.** Small and simple, a good shape for Core ML |
| **Strength control** | **Yes.** Blending the AI result with a plain enlargement keeps faces natural |

Its author also found that general-purpose Real-ESRGAN models look plastic or waxy on faces, and that single-frame models can shimmer on noisy tape. The model comparison used simulated tape, not real captures.

**Why AI cannot be the default.** SPAN at 2× has about 481,000 parameters ([paper, table 1](https://arxiv.org/pdf/2311.12770)), nearly all applied at every pixel. For 720×576 that is roughly 200 billion multiply-adds per frame, or about 20 trillion operations per second for 50p. That is several times what the MacBook Air M4's GPU can deliver even in theory. Video-Enhancer itself reports about 23 fps on an RTX 4070 SUPER. At an assumed 5 fps, one hour of 50p footage would take 10 hours.

**Candidates to compare in M4**

| | Candidate | Licence | Notes |
|---|---|---|---|
| A | Temperline's own detail stage | Ours | Baseline and default |
| B | [`VTLowLatencySuperResolutionScaler`](https://developer.apple.com/documentation/videotoolbox/vtlowlatencysuperresolutionscalerconfiguration) | System API, macOS 26+ | **Try first.** Built for speed, nothing to ship. Ask at run time which sizes and scales it supports |
| C | [`VTSuperResolutionScaler`](https://developer.apple.com/documentation/videotoolbox/vtsuperresolutionscalerconfiguration) | System API, macOS 26+ | May need a model download by the system. Only with the user's consent, as an exception to "no network" |
| D | [2x-NomosUni_span_multijpg](https://openmodeldb.info/models/2x-NomosUni-span-multijpg) | CC-BY-4.0, credit required | SPAN, about 2 MB. A general model, not trained for tape [VERIFY on owner clips] |
| E | [realesr-general-x4v3](https://github.com/xinntao/Real-ESRGAN) | BSD-3-Clause | Reported as smooth and slightly plastic |

**Rules for any AI candidate**

- Runs after deinterlacing, on **brightness only**. Colour comes from the normal path, so AI can never shift it.
- Blend with the plain enlargement. Start at 50% and tune by eye.
- Convert with Core ML in 16-bit, and compare the output with the original network on fixed test images. Do not hand-write the network without this check: Video-Enhancer's first version did, and its output was badly overexposed.
- Average brightness must stay within 0.5 levels of the input.
- Test on real Handycam clips, including faces, foliage and noisy night scenes.

**Outcome rules**

1. If a candidate wins the blind test **and** export stays above 2× real time with live preview intact, it may replace A inside "Natural", with no new setting.
2. If it clearly wins but is slow, it may appear as one extra Detail option, **"Best (slow)"**. Show the estimated time before starting. The live preview then refines only when paused.
3. Otherwise ship nothing. "No AI upscaler" is an acceptable result.

### 7.8 Auto Colour

**On by default, and a headline feature.** Side by side with the original, the owner should prefer the result almost every time. On its own, nobody should notice that anything was done.

It has two parts:

| Part | Purpose | When |
|---|---|---|
| **Fix** | Remove what is wrong: colour cast, grey blacks, dull whites, murky exposure | Only as far as the measurements prove it |
| **Lift** | A small, consistent boost in contrast and colour, because this camera looks a little dull even when nothing is wrong | Every normal clip |

#### What goes wrong in this footage

| Cause | Looks like | Consequence for the design |
|---|---|---|
| Auto white balance needs time after moving between indoors and outdoors. Sony advises [aiming at something white for about 10 seconds](https://helpguide.sony.net/gbmig/44501441/v1/us/contents/07/03/01/01.html) | A cast that fades during the clip | Correction must be able to change slowly within a shot |
| Auto Back Light [can make the picture bright or whitish](https://www.sony.ie/electronics/support/articles/00018377) | Washed-out, grey blacks | Black level and contrast matter as much as colour |
| Indoor bulbs and fluorescent tubes | Orange or green tint | Treat orange and green differently, see step 3 |
| Small sensor in low light | Weak colour with coloured noise | More colour also means more noise, so hold back in the dark |

#### What the research says

| Finding | Decision |
|---|---|
| When the camera model is unknown to the method, [statistical methods beat learned ones](https://arxiv.org/abs/1803.08326) for judging the light | Measure with statistics. No trained colour model in v1 |
| Any single statistic can be badly wrong: [Grey-World's worst quarter averages over 10° of error](https://arxiv.org/pdf/2005.02730) | Use several estimates. Act only when they agree |
| Simple red and blue gains [do not properly repair a finished camera picture](https://openaccess.thecvf.com/content_CVPR_2019/papers/Afifi_When_Color_Constancy_Goes_Wrong_Correcting_Improperly_White-Balanced_Images_CVPR_2019_paper.pdf), because the camera has already bent the colours | Correct the tint of shadows, midtones and highlights separately |
| For old video, [one colour transform per shot](https://arxiv.org/pdf/2610.26391) keeps it stable. In a [2025 video challenge](https://arxiv.org/html/2505.18988v1), table-based colour methods scored highest | One lookup table per shot, never per-frame decisions |

The code and data of the third paper are for research only, so they cannot be used here (11.1). Its lesson can.

**AI's role.** Apple's Vision framework recognises faces, people and scenes on the device, and macOS may run it on the Neural Engine. It decides *what must be protected*. It does not choose colours. Core Image [`autoAdjustmentFilters`](https://developer.apple.com/documentation/coreimage/ciimage/autoadjustmentfilters(options:)) is made for single photos and serves only as a comparison.

#### Step 1: Measure

- Split into shots at scene cuts. Take up to 32 frames per shot, spread evenly, after deinterlacing.
- Ignore black borders, clipped pixels, the outer 2% and very dark noise.
- Record: brightness percentiles (0.5, 5, 50, 95, 99.5), clipped share, noise level, colourfulness, and the tint of near-grey areas in shadows, midtones and highlights.
- Record the same tint for each quarter of the shot, to find slow drift.

#### Step 2: Recognise

On 3 to 5 frames, use [`ClassifyImageRequest`](https://developer.apple.com/documentation/vision/classifyimagerequest) for the scene, `DetectFaceRectanglesRequest` for faces and [`GeneratePersonSegmentationRequest`](https://developer.apple.com/documentation/vision/generatepersonsegmentationrequest) for people. Take skin colour only from pixels inside faces.

#### Step 3: Judge the colour cast

Four independent estimates of the light's tint:

1. **Grey pixels:** areas whose colour varies like a neutral surface
2. **Shades of Grey:** a weighted average that favours brighter pixels
3. **Highlights:** the tint of bright areas that are not clipped
4. **Skin:** if there are faces, how far the skin's hue is from the [skin-tone line](https://docs.kdenlive.org/en/tips_and_tricks/scopes/vectorscope_i_and_q_lines.html) used in professional grading. It is a rule of thumb, so accept a wide range and test on Indonesian and other skin tones

Confidence comes from agreement. Estimates within 3° of each other: full confidence. More than 8° apart: no cast correction. In between: scale smoothly.

**Then split the cast into two directions:**

| Direction | Correct by | Why |
|---|---|---|
| Green to magenta | Up to 80% | Almost never wanted. It comes from tubes and camera errors |
| Orange to blue | Up to 50% | Often part of the memory: lamps, candles, evening sun. Make it cleaner, not neutral |

#### Step 4: Decide

Limits at Amount 100%, on the 8-bit scale:

| Correction | Fix, only when needed | Lift, always on normal clips | Hard limit, both together |
|---|---|---|---|
| Black level | Move the darkest 0.5% towards black | None | Down 14 levels |
| White level | Move the brightest 0.5% towards white, with a soft shoulder | None | Up 22 levels |
| Midtones | Open up murky pictures | None | Gamma 0.85 to 1.12 |
| Contrast | None | Gentle S-curve, about 6% | 12% |
| White balance | As step 3 | None | About 600 K of warmth, and a similar step in tint |
| Colour | Raise low colourfulness | About 8% | 25%, mostly on muted colours, almost none on vivid ones |

- At most 0.5% of pixels may become newly clipped.
- Raise colour less in shadows, and less as measured noise rises.
- These are starting values. Tune them on the owner's footage in M4 and record every change.

#### Step 5: Protect

| Scene | Behaviour |
|---|---|
| Faces | Skin gets a third of the colour boost. Its hue may move only *towards* the natural range |
| Sunset, candles, stage, neon, fireworks | No warmth correction. Fix black level only. Half of Lift |
| Night | Stay dark. A quarter of the midtone limit, no extra colour in shadows |
| Snow, fog, white walls, sea, forest | Large single-colour areas do not count as a cast or as dullness |
| Sony NightShot (green infrared) | Contrast only |
| Black and white or sepia effect | Brightness and contrast only |
| Unsure | Fix at half strength. Keep Lift |

#### Step 6: Check itself

Apply the correction to the sampled frames and measure again. All must hold:

- Clipping within the limit
- Skin still in the natural range, and no further from it than before
- Tint smaller than before, and not overshooting to the other side
- Visible noise not raised by more than 15%
- Colourfulness not above a normal, healthy picture

If one fails, halve the part responsible and check again, up to three times. If it still fails, use only a safe Lift at half strength. **Auto Colour must never make a clip worse.**

#### Step 7: Apply

- Do the maths in 16-bit float or better: white balance in linear light, contrast on brightness, colour in a perceptual space such as Oklab, so that raising colour does not shift hues. Compress colours smoothly at the edge of the output range.
- Bake everything, manual sliders included, into **one 33×33×33 lookup table per shot**. Apply it in Metal with tetrahedral interpolation. This is one cheap step per frame, and identical in preview, export and histogram.
- **Slow drift:** if the quarters of a shot clearly differ in tint, use up to four sets of values along the shot and blend the *values* smoothly over at least 2 seconds. At real cuts, switch instantly.
- **Same event, same look:** pull clips recorded within 10 minutes of each other, with the same kind of scene, 30% towards their shared average. Neighbouring clips should match when edited together.

#### What the user sees

- The switch is on, with a one-line reason: "Removed a green tint, deepened blacks."
- The before/after divider shows the effect at once.
- Amount, four sliders and the histogram (5.5) for anyone who wants them. Nobody should need them.

#### How to build and tune it

1. Start with a small developer tool, not the app: clips in, one contact sheet out, with original, result and the measured values for each clip.
2. Use at least 20 owner clips, split into 12 for tuning and 8 kept aside for the final test.
3. Add an artificial test: take good-looking clips, add a known tint, greyness and dullness, and check how much is recovered.
4. After every change, regenerate all sheets and look at the worst three, not the average.
5. Compare with what the owner already has: **Auto Color in DaVinci Resolve** and **Auto in Premiere Pro's Lumetri**.

## 8. Architecture

```text
Temperline.xcodeproj
├── App/                     SwiftUI. No media logic.
├── Packages/
│   ├── TemperlineMPEG/      Pure Swift: demuxer, MPEG-2 decoder. Builds on Linux.
│   ├── TemperlineAnalysis/  Pure Swift: field order, clip facts, colour decisions. Builds on Linux.
│   ├── TemperlineEngine/    Metal deinterlacer, colour, scaler, detail, histogram.
│   ├── TemperlineMedia/     Card import, audio, writer, Vision, conversion job.
│   └── TemperlineMonitor/   CPU, GPU, heat. Undocumented readings isolated here.
├── Tools/quality/           Scoring scripts. Never shipped.
├── LICENSE                  AGPL-3.0
├── THIRD_PARTY.md
├── DECISIONS.md
└── AGENTS.md
```

### 8.1 Data flow

```text
file → FrameSource → Deinterlacer → Colour → Scale + Detail ─┬→ AVAssetWriter → file
     │                                                       └→ Live preview
     ├→ Colour analysis (once per shot) ──↗
     └→ Audio packets ── copied unchanged ───→ AVAssetWriter
```

### 8.2 Core interfaces

Names may be refined. The boundaries may not.

```swift
struct ClipInfo: Sendable {
    var raster: Raster              // width, height
    var frameRate: Rational         // 25/1 or 30000/1001
    var shape: DisplayShape         // .fourByThree, .sixteenByNine
    var scan: ScanType              // .topFirst, .bottomFirst, .progressive
    var scanSource: ScanSource      // .stream, .content, .user
    var duration: Rational
    var audio: AudioInfo?
}

protocol FrameSource: Sendable {
    func info() async throws -> ClipInfo
    /// Frames in display order, starting at or before `time`.
    func frames(from time: Rational) -> AsyncThrowingStream<VideoFrame, Error>
}

protocol Deinterlacing: Sendable {
    /// Emits two frames per interlaced input frame.
    func process(_ frames: AsyncThrowingStream<VideoFrame, Error>, info: ClipInfo)
        -> AsyncThrowingStream<VideoFrame, Error>
}

struct ColourValues: Sendable, Equatable {
    var black: Float, white: Float, gamma: Float, contrast: Float, colour: Float
    var shadowTint: SIMD2<Float>, midTint: SIMD2<Float>, highlightTint: SIMD2<Float>
}

struct ShotCorrection: Sendable, Equatable {
    var steps: [ColourValues]       // 1 normally, up to 4 when the tint drifts
    var confidence: Float           // 0 to 1, from agreement between estimates
    var reason: String              // shown in the inspector
}

protocol ColourAnalysing: Sendable {
    /// Pure function of the measurements, so it can be tested without video.
    func corrections(for shots: [ShotStatistics]) -> [ShotCorrection]
}

actor ConversionQueue {
    func add(_ urls: [URL]) async
    func start(_ settings: OutputSettings) async
    func stop() async
}
```

### 8.3 Rules

- Strict concurrency, no data races. The UI state lives in one `@MainActor @Observable` model.
- Every stage applies **back-pressure**: bounded buffers, at most about 8 decoded frames waiting. An unbounded `AsyncStream` is a bug.
- Cancellation reaches every stage within 200 ms.
- Clips convert in parallel when the Mac can take it (8.4).
- Preview and export MUST use the same engine code.
- Prevent idle sleep while converting.

### 8.4 Batch governor

One small component decides how many clips convert at once. It is automatic, with no setting. It aims for the shortest total time for the **whole queue**, while the Mac stays usable.

**More clips is not always faster.** All clips share one GPU, and many Macs have a single encoding engine. A second clip helps only when the first leaves hardware idle, for example while it waits on decoding or disk. So the governor measures instead of guessing.

**Speeding up**

1. Start with one clip.
2. After 10 seconds of steady running, add another if every signal below allows it.
3. Compare total frames per second across all clips. Keep the extra clip only if the total rises by at least 15%. Otherwise pause it, and remember that limit for this queue and output format.
4. Repeat, up to 4 clips.

**Backing off**

| Signal | Source | Keep going | Hold: add no more | Back off |
|---|---|---|---|---|
| Heat | `ProcessInfo.thermalState` | Nominal | Fair | Serious: down to 1 clip. Critical: pause all |
| Memory | [`makeMemoryPressureSource`](https://developer.apple.com/documentation/dispatch/dispatchsource/makememorypressuresource(eventmask:queue:)) | Normal | | Warning: remove 1 clip. Critical: down to 1, and free caches |
| Power | `ProcessInfo.isLowPowerModeEnabled` | Off | | On: 1 clip |
| Preview | Playing in real time | Paused | Playing | Preview drops frames: remove 1 clip |
| Total speed | Our own measurement | Rising | Flat | Falls 15% below its best for 10 s: remove 1 clip |

- **Back off at once, recover slowly.** Wait for 30 seconds of calm before adding a clip, so it never swings up and down.
- **Removing a clip pauses it, and never restarts it.** It keeps its place, releases its GPU buffers, and continues later from the next frame. No finished work is lost.
- At Critical heat, pause everything at a frame boundary. Resume with one clip once heat is back to Fair. Show "Paused to let your Mac cool down".
- The most recently started clip pauses first, so older ones finish.
- Use only public signals. **Never base decisions on GPU % or °C** from 5.9, since those may be missing.
- Each running clip has its own decoder, engine state and writer. Compiled Metal pipelines are shared.
- Start no clip unless the disk has room for all running clips.
- The decision logic is a pure function, `(signals, history) → target clip count`, so it can be tested without a hot Mac.
- Output MUST be identical in quality whatever the number of clips. The governor changes timing, never picture settings.

## 9. MPEG-2 reader

### Program stream demuxer

- Pack headers, system headers and PES packets with PTS/DTS, including 33-bit wrap-around.
- Video `0xE0`. MPEG audio `0xC0` to `0xDF`. Private stream 1 `0xBD`: AC-3 sub-streams `0x80` to `0x87`, LPCM `0xA0` to `0xA7`.
- Memory-map the file. Never load it whole.
- Seek by estimating a byte position, then scanning to the next sequence header and I-picture.
- Recover from damage by resynchronising at the next start code.

### Video decoder

- I, P and B pictures; frame and field pictures; frame, field, 16×8 and dual-prime prediction; both scan orders; both VLC table sets; custom quantiser matrices; 4:2:0.
- Slices decode in parallel. Use unsafe buffers in the inner loops only, behind safe interfaces.
- **All input is untrusted.** Corrupt files MUST never crash or read out of bounds. Conceal a damaged slice from the previous frame and continue.
- Target: at least 300 frames per second for 720×576 on the reference Mac.

### Audio

- Split AC-3 and Layer II into exact packets, and build a correct `CMAudioFormatDescription` for copying (6.6).
- For preview sound only, decode AC-3 and Layer II through AudioToolbox (`AVAudioConverter` or `AudioConverter`) [VERIFY on macOS 27].
- DVD LPCM is big-endian with its own header. Parse it directly.

## 10. Errors

| Situation | Message |
|---|---|
| Not SD | "Temperline only handles standard-definition video." |
| Unknown or damaged | "This file can't be read. It may be damaged or in an unsupported format." |
| Encrypted disc file | "This file is copy-protected." |
| Disk full | "There isn't enough space on <volume>. Free up <size>, then resume." |
| Source removed | "The original file is no longer available." |

Partial damage is not a failure: finish the clip and note "Some damaged frames were repaired". Technical details go to the unified log. No message ever shows an error code alone.

## 11. Privacy, signing and distribution

- No network access, analytics or accounts.
- **Updates** are manual: the About window links to the releases page. No updater in v1.
- **Diagnostics** without telemetry: Help > Copy Diagnostics puts the app version, Mac model, macOS version, clip facts and recent errors on the clipboard. No file names or folder paths.
- v1: Developer ID signed, notarised, hardened runtime, **not sandboxed**. Under App Sandbox, access to a dropped file does not include its folder, and the undocumented monitor readings would not be allowed on the App Store.
- For a later App Store version, turn the sandbox on, store the output folder as a security-scoped bookmark, and compile out GPU % and °C.

### 11.1 Licence: AGPL-3.0

- Add the full licence text as `LICENSE`, and `SPDX-License-Identifier: AGPL-3.0-only` to every source file.
- The About window shows the copyright, the licence, a link to the exact source for that version, and third-party credits. Every binary release has a matching source tag.
- Keep `THIRD_PARTY.md`: name, version, source link, licence and copyright for each item.

**What may be combined with it** (based on the [FSF licence list](https://www.gnu.org/licenses/license-list.html))

| Licence | Allowed? |
|---|---|
| MIT, BSD-2, BSD-3, Apache-2.0 | Yes, keep notices |
| CC-BY-4.0 (model weights, images) | Yes, with credit |
| LGPL-2.1+, GPL-2.0-**or-later**, GPL-3.0, AGPL-3.0 | Yes, but see the App Store note |
| GPL-2.0-**only** | **No** |
| Any NonCommercial or NoDerivatives licence, "research only", or no licence | **No** |

**This opens a fallback for the riskiest part.** If the M2 deinterlacer misses its gates, porting a compatible, proven component becomes possible, such as a field interpolator licensed GPL-2.0-or-later. Check the licence in the actual source file, not a summary, and get the owner's approval first.

**App Store note.** GPL-family licences are widely considered to conflict with App Store terms. As sole copyright holder, the owner can grant an extra permission for store distribution, or license his own code separately. That stops working once the app contains someone else's GPL-family code, or outside contributions without a suitable agreement. Direct download has no such problem. This is not legal advice; check with a lawyer before a store release.

**Contributions.** Decide before accepting the first pull request whether contributors sign an agreement that keeps this option open.

## 12. Quality and performance gates

### Quality

| Gate | Requirement |
|---|---|
| MPEG-2 decode | Within ±1 level per sample of FFmpeg's decoder on intra pictures, average PSNR of at least 50 dB over whole clips |
| Objective quality | At least **1.0 dB** above bwdif in average luma PSNR across the four ground-truth clips, and never below bwdif on any one |
| Flicker | At least 10% below bwdif, same average |
| Static content | Full vertical detail: at least 45 dB on a still test chart |
| Artefacts | No visible combing, ghosting or block edges in the owner's review clips |
| Detail | No visible halos at 200% zoom. Off, Natural and Crisp are clearly ordered in a blind view. Natural is preferred to Off on at least four of five owner clips |
| Auto Colour: preference | Blind, at the default Amount, on the 8 clips kept aside: preferred to the original on at least 7, and "worse" on none |
| Auto Colour: competition | Preferred to or tied with Resolve's Auto Color on at least 5 of those 8 |
| Auto Colour: restraint | Already well-balanced clips change by an average of under 4 ΔE2000. "Overdone" on none |
| Auto Colour: recovery | In the artificial test, average colour error falls by at least 60% |
| Auto Colour: stability | No visible flicker or pumping. One correction per shot, apart from smooth drift |
| Auto Colour: speed | Under 0.5 ms of GPU time per 720p frame |
| Audio | Packets extracted from the output are byte-identical to the source. Channel count and sample rate always match |
| Versus QTGMC | Blind A/B on at least five of the owner's clips, against the blog's "Slower" script. Temperline is preferred or tied in at least three |

PSNR alone does not decide it. QTGMC deliberately smooths noise, which PSNR penalises. The blind test is the final judge.

### Performance (targets, not yet measured)

The reference Mac has [one video encode engine](https://support.apple.com/en-al/122209), and **no fan**. Speed that lasts matters more than peak speed, so always measure a long queue as well as a short one. Before the public release, also test on an M1 with 8 GB, where at least 2× real time is acceptable.

| Metric | MacBook Air M4, 16 GB |
|---|---|
| PAL to HEVC, 720p, all stages on, first 5 minutes | At least 6× real time (300 fps out) |
| The same, after 30 minutes of continuous work | At least 4× real time (200 fps out) |
| Live preview, all stages on | Full 50 or 60 fps while not converting |
| Setting change to visible result | Under 50 ms |
| Colour analysis | Under 2 s per clip, in the background |
| Memory while converting | Under 600 MB with one clip, under 1.2 GB in total with several. Flat over a 60-minute clip |
| Batch | Never more than 5% slower than one clip at a time, measured over a 10-clip queue |
| Launch to usable window | Under 1 s |
| App size, installed | Under 15 MB, including any model |
| Idle | About 0% CPU and no GPU work with nothing playing |
| Preview after moving the playhead | Under 300 ms |
| Interface while converting | No dropped frames when scrolling or dragging the divider |

If quality and speed conflict, keep quality as long as speed stays above 2× real time.

## 13. Test material

| Purpose | Source |
|---|---|
| Ground truth, 704×576 at 60p | [Xiph test media](https://media.xiph.org/video/derf/y4m/): `soccer_4cif`, `ice_4cif`, `crew_4cif`, `city_4cif` |
| MPEG-2 edge cases | [FFmpeg FATE samples](https://fate-suite.ffmpeg.org/mpeg2/), including `mpeg2_field_encoding.ts` and `sony-ct3.bs` |
| Generated interlaced MPEG-2 | FFmpeg, as a developer tool: `ffmpeg -i in.y4m -target pal-dvd -flags +ilme+ildct out.mpg` |
| Real footage | At least five of the owner's own `.MPG` clips: fast pan, handheld, low light, fine detail, people moving |
| Colour | At least 20 owner clips: daylight, bulbs, fluorescent tubes, faces with different skin tones, sunset, night, NightShot, walking from indoors to outdoors, greenery, sea, and three that already look right |

Method for ground truth: take each pair of progressive frames, keep the top lines of the first and the bottom lines of the second, deinterlace, compare with the originals. Skip the first and last 8 frames. Repeat bottom-first.

Do not commit downloaded media. Provide a fetch script with checksums. The FATE transport-stream sample needs its video extracted first, since Temperline does not read `.ts`.

### Required automated tests

- Field order: both orders detected, a wrong flag corrected, progressive and static clips handled
- Output frame count is exactly twice the interlaced input
- Every row of the size table in 6.3
- Colour tags read back from finished files
- Auto Colour never exceeds its limits, for any random statistics
- Its self-check rejects deliberately bad corrections
- Conflicting tint estimates lead to no cast correction
- Auto Colour leaves neutral, monochrome and NightShot test images within their rules
- Everything off gives unchanged colour (6.4)
- Audio byte-for-byte comparison, and channel count for mono, stereo and 5.1 sources
- Card detection with disk images: Handycam layout, look-alike folders without valid video, AVCHD only, empty card, card present at launch
- Card copy: checksum mismatch, card removed midway, destination full, second import of the same card
- The card is unchanged after import and after direct conversion, compared file by file
- Formatting, on disk images only: refused for each failed condition, including a missing original, a changed checksum, an uncopied photo, a new recording and a swapped card. Never on a developer's real drive
- "Remember this option" never leads to formatting
- Folder import: nested folders, output folder inside the input folder, second import
- Monitor: missing or absurd sensor values hide the reading
- Governor: simulated heat, memory, power and speed sequences give the right clip count, with no rapid swinging
- Governor: pausing and resuming a clip gives the same frame count, timing and audio as an uninterrupted run
- Audio sync using a clip with a flash and beep, at the start and at 60 minutes
- Demuxer and decoder fuzzing with truncated and bit-flipped files
- Cancel midway: temporary file removed, source untouched
- Force-quit midway: queue restored, no broken file in the output folder
- Split recording: joined output matches an unsplit reference in frame count, picture and sound
- Recording date survives, including across time zones and daylight saving
- A deliberately truncated output is caught by the check before Done
- File naming never overwrites

## 14. Milestones

Each ends with a demo and a short report to the owner.

### M0: Prove the assumptions (small)
Resolve every [VERIFY] with a minimal test on a real Mac. Inspect three of the owner's files and record codec, field flags, audio format, shape, where the recording date is stored, and any companion files. List the complete folder structure of a real card. Run the spare-card format test in 5.10 and the editing-app sound test in 6.6. Include one split recording if there is one. Set up automatic builds and tests on a macOS runner. Get answers to section 17.
**Exit:** `DECISIONS.md` filled in. Project builds, signs and opens an empty window.

### M1: Read the footage
Demuxer, MPEG-2 decoder, clip analysis, tests.
**Exit:** the decode gate passes, field order is correct on every test clip and the owner's clips, and fuzzing runs for 10 minutes without a crash.

### M2: The deinterlacer (highest risk)
Metal engine plus scoring tools. Port the section 7 design, then tune. Set up a real QTGMC reference.
**Exit:** the objective, flicker and static gates pass. Side-by-side frames against bwdif and QTGMC go to the owner. **Stop here for approval.** If the gate is missed after a serious attempt, report the numbers and options instead of moving on.

### M3: End to end
Scaler, audio copy, writer, conversion job, driven by a plain test window.
**Exit:** one of the owner's files converts to H.264 and HEVC with byte-identical audio, correct sync, shape, colour tags and frame count, and plays in QuickTime Player. The HEVC file imports into DaVinci Resolve and Premiere Pro with picture and sound, and scrubs smoothly.

### M4: Auto Colour, then Detail
Auto Colour comes first and gets most of the time. Build the contact-sheet tool, tune on 12 clips, then run the blind test on the other 8. Compare with Resolve's Auto Color, Premiere's Lumetri Auto and `autoAdjustmentFilters`.
Then the detail stage and the AI detail comparison in 7.7, reporting speed on the reference Mac, app size, and blind-test results for each candidate.
**Exit:** all Auto Colour and Detail gates pass. Contact sheets for all 20 clips go to the owner. **Stop here for approval**, because taste is the owner's call. Expect more than one round.

### M5: The app
Card import (5.10), queue, folder import and output, all states, live preview, inspector with histogram and sliders, system monitor, shortcuts, notifications.
Add the batch governor last, after one clip at a time works.
**Exit:** a nested folder of 20 mixed files, including one damaged, converts unattended into the output folder. A real DCR-PJ5 card is detected and imported both ways, and is unchanged afterwards. All of section 5 works, and live preview meets its gate.

### M6: Polish
Performance work, accessibility, Indonesian, icon, notarisation.
**Exit:** every gate in section 12 passes, including the blind tests.

### After v1: Neural colour experiment
Try a small image-adaptive colour table model through Core ML, computed once per shot. It ships only if it beats Auto Colour in a blind test on the owner's footage, has a licence that permits distribution, obeys the limits in 7.8 and keeps the app under 15 MB.

## 15. Risks

| Risk | Response |
|---|---|
| Quality falls short of QTGMC | Settle it in M2, before any interface work. Levers: more passes, finer blocks, better spatial guess, then a licence-compatible port (11.1) |
| AI upscaling makes the app slow, heavy or fake-looking | Off by default, strict outcome rules (7.7) |
| Motion errors cause ghosts or wobble | Strict match weights, spatial fallback, scene-cut detection, review of difficult clips |
| MPEG-2 decoder edge cases | Conformance clips, comparison with FFmpeg, fuzzing |
| Agents invent APIs or claim untested success | Section 0, exit criteria with real output, owner approval between milestones |
| Auto Colour looks overdone or wrong | Agreement between four estimates, hard limits, protected scenes, self-check, owner approval in M4 |
| Sharpening exaggerates noise and MPEG blocks | Noise floor, dark-area reduction, neighbourhood clamp |
| AC-3 cannot be copied into MP4, or does not play there | Checked in M0. Fall back to `.mov`, then lossless conversion |
| macOS updates break GPU % or °C | Isolated, hidden when missing. Heat level always works |
| Formatting erases something that was not saved, or the wrong disk | Four conditions rechecked at the click, clear confirmation, tests on disk images only |
| The card's layout differs from other Sony models | Record a real card in M0. Dropping files always works |
| Scope creep | Section 3 non-goals |

## 16. Definition of done for v1

The owner opens Temperline, inserts the Handycam's card, accepts the suggested name, watches a live preview, presses Convert, walks away, and comes back to one named folder of smooth 50p files that are a little sharper and a little livelier, with the original sound untouched, and no longer needs the Windows machine.

## 17. Owner's answers

| Question | Answer |
|---|---|
| Which Mac? | MacBook Air M4, 16 GB, macOS 27.3. It is the reference Mac for every target |
| Editing apps? | Mostly DaVinci Resolve and Premiere Pro |
| Default format? | HEVC, with H.264 as the option for older devices. No ProRes: the SD source at about 9 Mb/s does not need it |
| After conversion? | Offer to format the card, under the conditions in 5.10 |
| MiniDV tapes? | None. DV support is removed |
| Who is it for? | The owner first. Public GitHub releases later |
| Main goal? | Make the Handycam footage watchable, and editable in a modern editing suite |

**Still open. Ask in M0; until then, use the default.**

| Question | Why it matters | Default |
|---|---|---|
| PAL, NTSC or both? | Test priority | PAL first |
| Any recording longer than 2 GB? | Joining needs a real sample | Test with artificially split files |
| Paid Apple Developer account? | Needed before public releases, so downloads open without warnings | Sign locally until M6 |

## Appendix A: Kickoff prompt

Put this file in the repository root as `PRD.md`, then give your agent this:

```text
You are building Temperline, a native macOS app. Read PRD.md in full first.
Section 0 is binding.

Start with milestone M0 only. Before writing code:
1. List every [VERIFY] item and how you will test it.
2. Look up the current Apple documentation for each API involved and link it.
3. State what you can and cannot run in this environment.
4. Ask me for anything you need, including sample footage.

Then carry out M0, fill in DECISIONS.md, and stop with a report showing
the commands you ran and their real output. Do not begin M1 until I approve.
```

## Appendix B: AGENTS.md starter

```text
- Source of truth: PRD.md. Decisions and deviations: DECISIONS.md.
- One milestone at a time. Stop at each exit gate for approval.
- Swift 6 language mode, warnings as errors, no third-party runtime dependencies.
- Confirm Apple APIs against current documentation before first use.
- Licence is AGPL-3.0-only. SPDX header in every source file.
- No third-party code or weights without approval and an entry in THIRD_PARTY.md. NonCommercial and GPL-2.0-only are never allowed.
- Every change passes the three tests: performant, lean, beautiful.
- Media logic never goes in App/. Views never touch AVFoundation or Metal directly.
- No per-frame colour decisions: one correction per shot, apart from the smooth drift in PRD 7.8.
- Never change audio channel count. Copy audio unless PRD 6.6 allows otherwise.
- No force unwraps or try! outside tests. Input files are untrusted.
- Every bug fix comes with a test that failed before the fix.
- Report what you ran, what passed, what failed and what you could not test.
```

## Appendix C: Platform snapshot, December 2026

- [Xcode 27.1](https://developer.apple.com/documentation/xcode-release-notes/xcode-27_1-release-notes) includes Swift 6.4 and the macOS 27 SDK, and requires macOS 26.6 or later on the development Mac.
- The deployment target is macOS 26. The owner is on 27.3, and requiring 26 avoids fallback code for older systems, including for Apple's upscalers. Guard macOS 27 APIs with `if #available`.
- Check for newer releases before starting.
