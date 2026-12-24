// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineRust

extension Rational {
    init(_ time: RustTime) {
        self.init(time.numerator, time.denominator)
    }

    var rustTime: RustTime {
        RustTime(numerator: numerator, denominator: denominator)
    }
}

extension ClipInfo {
    init(_ raw: RustClipInfo) {
        let shape: DisplayShape =
            switch raw.shape {
            case .fourByThree: .fourByThree
            case .sixteenByNine: .sixteenByNine
            }
        let scan: ScanType =
            switch raw.scan {
            case .topFirst: .topFirst
            case .bottomFirst: .bottomFirst
            case .progressive: .progressive
            }
        let source: ScanSource =
            switch raw.scanSource {
            case .stream: .stream
            case .content: .content
            case .user: .user
            }
        self.init(
            raster: Raster(width: raw.width, height: raw.height), frameRate: Rational(raw.frameRate), shape: shape,
            scan: scan, scanSource: source, duration: Rational(raw.duration), audio: raw.audio.map(AudioInfo.init),
            usesRepeatFirstField: raw.usesRepeatFirstField)
    }
}

extension AudioInfo {
    init(_ raw: RustClipInfo.Audio) {
        let codec: AudioCodec =
            switch raw.codec {
            case .ac3: .ac3
            case .mpegLayer2: .mpegLayer2
            case .lpcm: .lpcm
            }
        self.init(codec: codec, sampleRate: raw.sampleRate, channels: raw.channels, bitsPerSample: raw.bitsPerSample)
    }
}

extension ColourChange {
    init(_ raw: RustColourChange) {
        let kind: Kind =
            switch raw.kind {
            case .blacks: .blacks
            case .highlights: .highlights
            case .shadows: .shadows
            case .contrast: .contrast
            case .colour: .colour
            case .warmth: .warmth
            case .greenTint: .greenTint
            case .magentaTint: .magentaTint
            }
        self.init(kind: kind, percent: raw.percent)
    }
}

extension RustClipSettings {
    init(_ settings: ClipSettings) {
        self.init()
        fieldOrder =
            switch settings.fieldOrder {
            case .automatic: .automatic
            case .topFirst: .topFirst
            case .bottomFirst: .bottomFirst
            }
        shape =
            switch settings.shape {
            case .automatic: .automatic
            case .fourByThree: .fourByThree
            case .sixteenByNine: .sixteenByNine
            }
        autoColour = settings.autoColour
        amount = settings.amount
        brightness = settings.brightness
        contrast = settings.contrast
        warmth = settings.warmth
        colour = settings.colour
        trimStart = settings.trim?.start
        trimEnd = settings.trim?.end
        stabilisation = settings.stabilisation
        remaster = settings.remaster
    }
}

extension RustOutputSettings {
    init(_ settings: OutputSettings) {
        self.init(size: settings.size, detail: settings.detail)
        codec =
            switch settings.format {
            case .hevc: .hevc
            case .h264: .h264
            }
    }

    init(size: SizeSetting, detail: DetailLevel) {
        let dimensions: RustOutputSettings.Size =
            switch size {
            case .original: .original
            case .hd720: .hd720
            case .hd1080: .hd1080
            }
        let sharpening: RustConfiguration.Detail =
            switch detail {
            case .off: .off
            case .natural: .natural
            case .crisp: .crisp
            }
        self.init(size: dimensions, detail: sharpening)
    }
}
