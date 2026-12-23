// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

enum AppPaths {
    static var support: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return base.appendingPathComponent("Temperline", isDirectory: true)
    }

    static var queue: URL { support.appendingPathComponent("Queue.plist") }
    static var locations: URL { support.appendingPathComponent("QueueLocations.plist") }
    static var cardSession: URL { support.appendingPathComponent("CardSession.plist") }
    static var ledger: URL { support.appendingPathComponent("ImportLedger.plist") }

    static var defaultDestination: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Movies", isDirectory: true)
            .appendingPathComponent("Temperline", isDirectory: true)
    }
}

struct Preferences: Codable, Equatable {
    var outputSettings = OutputSettings()
    var destinationPath: String?
    var inspectorShown = true
    var rememberCardOption = false
    var cardCopyFirst = true
    var cardLocationPath: String?
    var askOnCardInsert = true
    var cardDetection: CardDetectionScope?
    var fullQualityPreview: Bool?
}

enum PreferencesStore {
    private static let key = "Temperline.Preferences.v1"

    static func load() -> Preferences {
        guard let data = UserDefaults.standard.data(forKey: key) else { return Preferences() }
        return (try? JSONDecoder().decode(Preferences.self, from: data)) ?? Preferences()
    }

    static func save(_ preferences: Preferences) {
        guard let data = try? JSONEncoder().encode(preferences) else { return }
        UserDefaults.standard.set(data, forKey: key)
    }
}
