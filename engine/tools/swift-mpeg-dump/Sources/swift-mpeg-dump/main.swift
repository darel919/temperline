// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG

let arguments = CommandLine.arguments
guard arguments.count == 2 || arguments.count == 3 else {
    FileHandle.standardError.write(Data("usage: swift-mpeg-dump <input.mpg> [planes.yuv]\n".utf8))
    exit(2)
}

func decode(_ input: URL, into output: FileHandle?) throws -> Int {
    var reader = try VideoReader(url: input)
    var frames = 0
    while let frame = try reader.next() {
        frames += 1
        for plane in [frame.luma, frame.cb, frame.cr] {
            try output?.write(contentsOf: plane.samples)
        }
    }
    return frames
}

var output: FileHandle?
if arguments.count == 3 {
    let url = URL(filePath: arguments[2])
    try Data().write(to: url)
    output = try FileHandle(forWritingTo: url)
}

let clock = ContinuousClock()
let start = clock.now
let frames = try decode(URL(filePath: arguments[1]), into: output)
let elapsed = start.duration(to: clock.now).components
let seconds = Double(elapsed.seconds) + Double(elapsed.attoseconds) / 1e18
try output?.close()
print("frames=\(frames) seconds=\(seconds) fps=\(Double(frames) / seconds)")
