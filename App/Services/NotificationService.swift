// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import UserNotifications

enum NotificationService {
    static func requestAuthorization() {
        Task.detached(priority: .utility) {
            _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])
        }
    }

    static func postQueueFinished(count: Int) {
        let content = UNMutableNotificationContent()
        content.title = String(localized: "Conversion finished")
        content.body =
            count == 1
            ? String(localized: "1 clip is ready.")
            : String(localized: "\(count) clips are ready.")
        let request = UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil)
        Task.detached(priority: .utility) {
            try? await UNUserNotificationCenter.current().add(request)
        }
    }
}
