// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMedia
import TemperlineMPEG

extension AppModel {
    func setSetting<Value>(
        _ keyPath: WritableKeyPath<ClipSettings, Value>, to value: Value, for id: UUID? = nil
    ) {
        guard let target = id ?? selectedEntry?.id, let index = index(of: target) else { return }
        entries[index].item.settings[keyPath: keyPath] = value
        if selectedEntry?.id == target {
            loadPreviewForSelection()
        }
        scheduleQueueSave()
    }

    func copyColourToSelected() {
        guard let source = selectedEntry, selection.count > 1 else { return }
        let settings = source.item.settings
        for index in entries.indices
        where selection.contains(entries[index].id) && entries[index].id != source.id {
            entries[index].item.settings.autoColour = settings.autoColour
            entries[index].item.settings.amount = settings.amount
            entries[index].item.settings.brightness = settings.brightness
            entries[index].item.settings.contrast = settings.contrast
            entries[index].item.settings.warmth = settings.warmth
            entries[index].item.settings.colour = settings.colour
            entries[index].item.settings.remaster = settings.remaster
        }
        scheduleQueueSave()
        loadPreviewForSelection()
    }

    func reasonText(for entry: QueueEntry) -> String? {
        guard entry.item.settings.autoColour, let plan = entry.analysis?.colour else { return nil }
        let reason = plan.reason
        guard reason.rawValue != 0 else { return nil }
        var phrases: [String] = []
        if reason.contains(.removedGreenTint) { phrases.append(String(localized: "removed a green tint")) }
        if reason.contains(.removedMagentaTint) { phrases.append(String(localized: "removed a magenta tint")) }
        if reason.contains(.removedWarmCast) { phrases.append(String(localized: "removed a warm cast")) }
        if reason.contains(.removedCoolCast) { phrases.append(String(localized: "removed a cool cast")) }
        if reason.contains(.deepenedBlacks) { phrases.append(String(localized: "deepened blacks")) }
        if reason.contains(.brightenedWhites) { phrases.append(String(localized: "brightened whites")) }
        if reason.contains(.openedShadows) { phrases.append(String(localized: "opened shadows")) }
        if reason.contains(.liftedContrast) { phrases.append(String(localized: "lifted contrast")) }
        if reason.contains(.liftedColour) { phrases.append(String(localized: "lifted colour")) }
        if reason.contains(.heldBackNoise) { phrases.append(String(localized: "held back noise")) }
        if reason.contains(.protectedFaces) { phrases.append(String(localized: "protected faces")) }
        if reason.contains(.protectedScene) { phrases.append(String(localized: "protected the scene")) }
        if reason.contains(.driftBlended) { phrases.append(String(localized: "smoothed a colour drift")) }
        if reason.contains(.sameEventMatched) { phrases.append(String(localized: "matched neighbouring clips")) }
        if reason.contains(.noCastFound) { phrases.append(String(localized: "found no colour cast")) }
        guard !phrases.isEmpty else { return nil }
        let joined = phrases.joined(separator: ", ")
        return joined.prefix(1).uppercased() + joined.dropFirst() + "."
    }

    func detectedFieldOrderText(for entry: QueueEntry) -> String {
        guard let info = entry.info else { return String(localized: "Unknown") }
        return Formatters.scan(info.scan)
    }

    func detectedShapeText(for entry: QueueEntry) -> String {
        guard let info = entry.info else { return String(localized: "Unknown") }
        return Formatters.shape(info.shape)
    }

    func outputSizeText(for entry: QueueEntry) -> String {
        guard let info = entry.info else { return String(localized: "Unknown") }
        let raster = OutputSizing.size(raster: info.raster, shape: info.shape, setting: outputSettings.size)
        return Formatters.raster(raster)
    }

    func outputFrameRateText(for entry: QueueEntry) -> String {
        guard let info = entry.info else { return String(localized: "Unknown") }
        let rate = info.scan == .progressive ? info.frameRate.seconds : info.frameRate.seconds * 2
        return "\(Int(rate.rounded())) fps"
    }

    func standardAndShape(for entry: QueueEntry) -> String {
        guard let info = entry.info else { return "" }
        return "\(Formatters.standard(info)) · \(Formatters.shape(info.shape))"
    }

    func recordedDate(for entry: QueueEntry) -> Date? {
        (try? entry.url.resourceValues(forKeys: [.contentModificationDateKey]))?
            .contentModificationDate
    }

    func recordedDateIsImplausible(for entry: QueueEntry) -> Bool {
        guard let date = recordedDate(for: entry) else { return false }
        return RecordingDateResolver.isImplausible(date)
    }
}
