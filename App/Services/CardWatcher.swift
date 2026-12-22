// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation

@MainActor
final class CardWatcher {
    private var observers: [NSObjectProtocol] = []
    var onMount: ((URL) -> Void)?
    var onUnmount: ((URL) -> Void)?

    func start() {
        guard observers.isEmpty else { return }
        let center = NSWorkspace.shared.notificationCenter
        observers.append(
            center.addObserver(
                forName: NSWorkspace.didMountNotification, object: nil, queue: nil
            ) { [weak self] note in
                guard let url = note.userInfo?[NSWorkspace.volumeURLUserInfoKey] as? URL else { return }
                Task { @MainActor [weak self] in self?.onMount?(url) }
            })
        observers.append(
            center.addObserver(
                forName: NSWorkspace.didUnmountNotification, object: nil, queue: nil
            ) { [weak self] note in
                guard let url = note.userInfo?[NSWorkspace.volumeURLUserInfoKey] as? URL else { return }
                Task { @MainActor [weak self] in self?.onUnmount?(url) }
            })
    }

    func stop() {
        let center = NSWorkspace.shared.notificationCenter
        for observer in observers {
            center.removeObserver(observer)
        }
        observers.removeAll()
    }
}
