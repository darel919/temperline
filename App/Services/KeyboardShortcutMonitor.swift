// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation

@MainActor
final class KeyboardShortcutMonitor {
    private var monitor: Any?
    var onSpace: (() -> Void)?
    var onStep: ((Int) -> Void)?
    var onRemove: (() -> Void)?
    var onDeselect: (() -> Void)?
    var onDivider: ((Double) -> Void)?
    var onMarkIn: (() -> Void)?
    var onMarkOut: (() -> Void)?

    func start() {
        guard monitor == nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            return self.handle(event) ? nil : event
        }
    }

    func stop() {
        if let monitor {
            NSEvent.removeMonitor(monitor)
        }
        monitor = nil
    }

    private func handle(_ event: NSEvent) -> Bool {
        guard let window = event.window, window.isMainWindow, window.attachedSheet == nil else { return false }
        let modifiers = event.modifierFlags.intersection([.command, .option, .control])
        if modifiers == .option {
            if event.keyCode == 123 {
                onDivider?(-0.05)
                return true
            }
            if event.keyCode == 124 {
                onDivider?(0.05)
                return true
            }
        }
        guard event.modifierFlags.intersection([.command, .option, .control, .shift]).isEmpty else {
            return false
        }
        guard !(event.window?.firstResponder is NSTextView) else { return false }
        switch event.charactersIgnoringModifiers?.lowercased() {
        case "i":
            onMarkIn?()
            return true
        case "o":
            onMarkOut?()
            return true
        default:
            break
        }
        switch event.keyCode {
        case 49:
            onSpace?()
            return true
        case 123:
            onStep?(-1)
            return true
        case 124:
            onStep?(1)
            return true
        case 53:
            onDeselect?()
            return true
        case 51, 117:
            onRemove?()
            return true
        default:
            return false
        }
    }
}
