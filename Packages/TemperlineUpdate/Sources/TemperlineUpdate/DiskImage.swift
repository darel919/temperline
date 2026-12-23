// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

enum DiskImage {
    static func withMounted(_ image: URL, at mountPoint: URL, _ body: (URL) throws -> Void) async throws {
        try FileManager.default.createDirectory(at: mountPoint, withIntermediateDirectories: true)
        try await hdiutil(["attach", image.path, "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mountPoint.path])
        let outcome = Result { try body(mountPoint) }
        try await hdiutil(["detach", mountPoint.path, "-force"])
        try outcome.get()
    }

    private static func hdiutil(_ arguments: [String]) async throws {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/hdiutil")
        process.arguments = arguments
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        let status = try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Int32, Error>) in
            process.terminationHandler = { continuation.resume(returning: $0.terminationStatus) }
            do {
                try process.run()
            } catch {
                process.terminationHandler = nil
                continuation.resume(throwing: error)
            }
        }
        guard status == 0 else { throw UpdateError.diskImageFailed }
    }
}
