// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG
import Testing

@testable import TemperlineMedia

struct AnalysisHelperTests {
    @Test func failingHelperStillSurfacesTheRealError() async {
        let missing = URL(fileURLWithPath: "/nonexistent/clip.mpg")
        await #expect(throws: (any Error).self) {
            try await AnalysisHelper.analyse(missing, helper: URL(fileURLWithPath: "/usr/bin/false"))
        }
    }

    @Test func crashingHelperDoesNotRepeatTheWorkInsideTheApp() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let helper = folder.appendingPathComponent("helper.sh")
        try Data("#!/bin/sh\nkill -SEGV $$\n".utf8).write(to: helper)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: helper.path)

        await #expect(throws: AnalysisHelperError.self) {
            try await AnalysisHelper.analyse(helper, helper: helper)
        }
    }

    @Test func helperOutputIsTheAnalysis() async throws {
        let expected = ClipAnalysis(
            info: ClipInfo(
                raster: Raster(width: 720, height: 576), frameRate: Rational(25, 1), shape: .sixteenByNine, scan: .topFirst,
                scanSource: .stream, duration: Rational(2, 1), audio: nil, usesRepeatFirstField: false),
            colour: ColourPlan(shots: []), fieldOrderConfidence: 1)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let reply = folder.appendingPathComponent("reply.json")
        try JSONEncoder().encode(expected).write(to: reply)
        let helper = folder.appendingPathComponent("helper.sh")
        try Data("#!/bin/sh\ncat '\(reply.path)'\n".utf8).write(to: helper)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: helper.path)

        let analysis = try await AnalysisHelper.run(helper, url: reply)
        #expect(analysis == expected)
    }
}
