// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

public final class PauseGate: @unchecked Sendable {
    private let lock = NSLock()
    private var paused = false
    private var controls: [RustControl] = []

    public init() {}

    public var isPaused: Bool { lock.withLock { paused } }

    public func pause() {
        lock.withLock {
            paused = true
            controls.forEach { $0.pause() }
        }
    }

    public func resume() {
        lock.withLock {
            paused = false
            controls.forEach { $0.resume() }
        }
    }

    func attach(_ control: RustControl) {
        lock.withLock {
            controls.append(control)
            if paused { control.pause() }
        }
    }

    func detach(_ control: RustControl) {
        lock.withLock { controls.removeAll { $0 === control } }
    }
}
