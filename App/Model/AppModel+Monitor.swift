// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia
import TemperlineMonitor

extension AppModel {
    func startMonitor() {
        guard monitorTask == nil else { return }
        monitorTask = Task { [weak self] in
            let monitor = SystemMonitor()
            while !Task.isCancelled {
                let reading = await monitor.sample()
                guard let self else { return }
                self.monitorReading = reading
                self.monitorHistory.append(reading)
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }

    func stopMonitor() {
        monitorTask?.cancel()
        monitorTask = nil
    }

    var activeClipsText: String? {
        guard isConverting else { return nil }
        if runningCount <= 1 {
            if monitorReading?.heat == .hot || monitorReading?.heat == .critical {
                return String(localized: "1 clip, Mac is hot")
            }
            return String(localized: "1 clip")
        }
        return String(format: String(localized: "%lld clips at once"), runningCount)
    }

    func copyDiagnostics() {
        let text = Diagnostics.text(entries: entries, issues: recentIssues)
        NSPasteboardWriter.copy(text)
    }

    func showAboutPanel() {
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = .center
        let plain: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 11),
            .foregroundColor: NSColor.secondaryLabelColor,
            .paragraphStyle: paragraph,
        ]
        let credits = NSMutableAttributedString()
        credits.append(
            NSAttributedString(
                string: String(localized: "Interlaced in. Smooth out.") + "\n", attributes: plain))
        credits.append(
            NSAttributedString(
                string: String(
                    localized: "Licensed under the GNU Affero General Public License v3.0 (AGPL-3.0-only)."
                ) + "\n", attributes: plain))
        if let source = BuildInfo.sourceURL {
            var link = plain
            link[.link] = source
            credits.append(
                NSAttributedString(string: source.absoluteString + "\n", attributes: link))
        }
        if let releases = URL(string: "\(BuildInfo.repository)/releases") {
            var link = plain
            link[.link] = releases
            credits.append(NSAttributedString(string: releases.absoluteString, attributes: link))
        }
        NSApp.orderFrontStandardAboutPanel(options: [
            .credits: credits,
            .applicationName: "Temperline",
            .applicationVersion: BuildInfo.version,
            .version: "",
        ])
    }
}

enum NSPasteboardWriter {
    static func copy(_ text: String) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }
}
