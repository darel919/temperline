// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMPEG

struct MotionAnalysis: Sendable {
    var path: CameraPath
    var displayAspect: Float

    func plan(strength: Double) -> StabilisationPlan {
        StabilisationPlan(path: path, strength: strength, displayAspect: displayAspect)
    }
}

enum MotionAnalyzer {
    private static let batch = 32

    static func analyse(_ files: [MediaFile], info: ClipInfo, gate: PauseGate? = nil) async throws -> MotionAnalysis {
        let square = OutputSizing.size(raster: info.raster, shape: info.shape, setting: .original)
        let displayAspect = Float(square.width) / Float(square.height)
        var path = CameraPath(pixelAspect: displayAspect * Float(info.raster.height) / Float(info.raster.width))
        let framePeriod = Double(info.frameRate.denominator) / Double(info.frameRate.numerator)
        let first = info.scan == .topFirst ? 0 : 1
        var video = VideoSequence(files: files)
        var fields: [CameraPath.Field] = []
        while let frame = try video.next() {
            try Task.checkCancellation()
            await gate?.checkpoint()
            let time = frame.presentationTime.seconds
            if info.scan == .progressive {
                fields.append(CameraPath.Field(luma: frame.luma, parity: nil, time: time))
            } else {
                fields.append(CameraPath.Field(luma: frame.luma, parity: first, time: time))
                fields.append(CameraPath.Field(luma: frame.luma, parity: 1 - first, time: time + framePeriod / 2))
            }
            if fields.count >= batch {
                await path.add(fields)
                fields.removeAll(keepingCapacity: true)
            }
        }
        await path.add(fields)
        return MotionAnalysis(path: path, displayAspect: displayAspect)
    }
}
