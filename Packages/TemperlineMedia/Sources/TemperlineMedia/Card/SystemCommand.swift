// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

struct CommandOutput: Sendable {
    let status: Int32
    let standardOutput: String
    let standardError: String

    var succeeded: Bool { status == 0 }
}

enum SystemCommandError: Error, Equatable, LocalizedError {
    case executableMissing(URL)

    var errorDescription: String? {
        switch self {
        case .executableMissing(let url):
            return "The tool \(url.lastPathComponent) is missing."
        }
    }
}

enum SystemCommand {
    static func run(executable: URL, arguments: [String]) throws -> CommandOutput {
        guard FileManager.default.isExecutableFile(atPath: executable.path) else {
            throw SystemCommandError.executableMissing(executable)
        }
        let process = Process()
        process.executableURL = executable
        process.arguments = arguments
        let outputPipe = Pipe()
        let errorPipe = Pipe()
        process.standardOutput = outputPipe
        process.standardError = errorPipe
        try process.run()
        let output = outputPipe.fileHandleForReading.readDataToEndOfFile()
        let error = errorPipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        return CommandOutput(
            status: process.terminationStatus,
            standardOutput: String(decoding: output, as: UTF8.self),
            standardError: String(decoding: error, as: UTF8.self)
        )
    }
}
