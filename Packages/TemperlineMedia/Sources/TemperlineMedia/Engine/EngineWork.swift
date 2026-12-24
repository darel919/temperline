// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

enum EngineWork {
    static func translated<T>(_ work: () throws -> T) throws -> T {
        do {
            return try work()
        } catch let failure as RustFailure {
            throw translation(of: failure)
        }
    }

    static func run<T: Sendable>(
        qos: DispatchQoS.QoSClass = .userInitiated, _ work: @escaping @Sendable () throws -> T
    ) async throws -> T {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: qos).async {
                continuation.resume(with: Result { try translated(work) })
            }
        }
    }

    static func run<T: Sendable>(
        cancelling control: RustControl, qos: DispatchQoS.QoSClass = .userInitiated,
        _ work: @escaping @Sendable () throws -> T
    ) async throws -> T {
        try await withTaskCancellationHandler {
            try await run(qos: qos, work)
        } onCancel: {
            control.cancel()
        }
    }

    static func translation(of failure: RustFailure) -> any Error {
        switch failure.kind {
        case .notStandardDefinition: MediaError.notStandardDefinition
        case .unreadable, .noFrames: MediaError.unreadable
        case .readFailed: MediaError.readFailed
        case .copyProtected: MediaError.copyProtected
        case .cancelled: CancellationError()
        case .mismatchedParts: ConversionError.mismatchedParts
        case .unsupportedFilmCadence: ConversionError.unsupportedFilmCadence
        case .diskFull: ConversionError.insufficientSpace(needed: 0)
        case .writeFailed, .encodeFailed, .outputExists: ConversionError.writerFailed(failure.message)
        case .verificationFailed: ConversionError.verificationFailed(failure.message)
        case .allocationFailed, .renderFailed, .unsupportedConfiguration, .invalidArgument: failure
        }
    }
}
