// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

enum AnalysisHelperError: Error {
    case crashed
}

public enum AnalysisHelper {
    static let flag = "--analyse"

    public static func serveIfRequested() {
        let arguments = CommandLine.arguments
        guard arguments.count == 3, arguments[1] == flag else { return }
        let url = URL(fileURLWithPath: arguments[2])
        Task.detached {
            do {
                let analysis = try await ClipAnalyzer.analyse(url)
                try FileHandle.standardOutput.write(contentsOf: JSONEncoder().encode(analysis))
                exit(EXIT_SUCCESS)
            } catch {
                exit(EXIT_FAILURE)
            }
        }
        dispatchMain()
    }

    public static func analyse(_ url: URL, helper: URL? = Bundle.main.executableURL) async throws -> ClipAnalysis {
        if let helper {
            do {
                return try await run(helper, url: url)
            } catch AnalysisHelperError.crashed {
                throw AnalysisHelperError.crashed
            } catch {
                try Task.checkCancellation()
            }
        }
        return try await ClipAnalyzer.analyse(url)
    }

    static func run(_ helper: URL, url: URL) async throws -> ClipAnalysis {
        let process = Process()
        let output = Pipe()
        process.executableURL = helper
        process.arguments = [flag, url.path]
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        process.qualityOfService = .userInitiated
        try Task.checkCancellation()
        try process.run()
        let data = await withTaskCancellationHandler {
            await drain(output.fileHandleForReading, of: process)
        } onCancel: {
            process.terminate()
        }
        try Task.checkCancellation()
        if process.terminationReason == .uncaughtSignal { throw AnalysisHelperError.crashed }
        return try JSONDecoder().decode(ClipAnalysis.self, from: data)
    }

    private static func drain(_ handle: FileHandle, of process: Process) async -> Data {
        await withCheckedContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                let data = handle.readDataToEndOfFile()
                process.waitUntilExit()
                continuation.resume(returning: data)
            }
        }
    }
}
