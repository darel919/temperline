// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG

struct VideoSequence {
    private let files: [MediaFile]
    private var index = 0
    private var reader: VideoReader
    private var offset = Rational.zero

    init(files: [MediaFile]) {
        self.files = files
        reader = files[0].video()
    }

    mutating func next() throws -> VideoFrame? {
        while true {
            if var frame = try reader.next() {
                frame.presentationTime = frame.presentationTime + offset
                return frame
            }
            guard index + 1 < files.count else { return nil }
            offset = offset + files[index].info.duration
            index += 1
            reader = files[index].video()
        }
    }
}

struct AudioSequence {
    private let files: [MediaFile]
    private var index = 0
    private var reader: AudioReader
    private var offset = Rational.zero
    private var held: AudioPacket?

    init(files: [MediaFile]) {
        self.files = files
        reader = files[0].audio()
    }

    mutating func peek() throws -> AudioPacket? {
        if held == nil { held = try read() }
        return held
    }

    mutating func pop() {
        held = nil
    }

    private mutating func read() throws -> AudioPacket? {
        while true {
            if var packet = try reader.next() {
                packet.time = packet.time + offset
                let end = packet.time + Rational(Int64(packet.samples), Int64(packet.info.sampleRate))
                if end > offset && end > .zero { return packet }
                continue
            }
            guard index + 1 < files.count else { return nil }
            offset = offset + files[index].info.duration
            index += 1
            reader = files[index].audio()
        }
    }
}
