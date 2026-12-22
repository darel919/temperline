// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia
import UniformTypeIdentifiers

private struct FolderImport: Sendable {
    let root: URL
    let scan: FolderScan
}

private struct ScannedImport: Sendable {
    var folders: [FolderImport] = []
    var singleAdded: [FolderClip] = []
    var singleConverted: [FolderClip] = []
    var skipped = 0
}

extension AppModel {
    func importURLs(_ urls: [URL]) {
        guard !urls.isEmpty else { return }
        Task { await performImport(urls) }
    }

    func performImport(_ urls: [URL]) async {
        let destination = self.destination
        let scanned = await Task.detached(priority: .userInitiated) { () -> ScannedImport in
            var result = ScannedImport()
            for url in urls {
                var isDirectory: ObjCBool = false
                guard FileManager.default.fileExists(atPath: url.path, isDirectory: &isDirectory) else {
                    result.skipped += 1
                    continue
                }
                if isDirectory.boolValue {
                    guard let scan = try? FolderScanner.scan(input: url, output: destination) else {
                        result.skipped += 1
                        continue
                    }
                    result.folders.append(FolderImport(root: url, scan: scan))
                } else {
                    guard FolderScanner.supportedExtensions.contains(url.pathExtension.lowercased()) else {
                        result.skipped += 1
                        continue
                    }
                    let clip = FolderClip(url: url, relativePath: url.lastPathComponent)
                    if FolderScanner.isAlreadyConverted(clip, output: destination) {
                        result.singleConverted.append(clip)
                    } else {
                        result.singleAdded.append(clip)
                    }
                }
            }
            return result
        }.value
        apply(scanned)
    }

    private func apply(_ scanned: ScannedImport) {
        var known = Set(entries.flatMap { $0.item.allSources.map { $0.standardizedFileURL.path } })
        var summary = ImportSummary()
        var added: [QueueEntry] = []

        for folder in scanned.folders {
            added += makeEntries(
                clips: folder.scan.added, rootKey: folder.root.path, known: &known, summary: &summary)
            added += makeConvertedEntries(
                clips: folder.scan.alreadyConverted, known: &known, summary: &summary)
            summary.skipped += folder.scan.skipped
        }
        added += makeEntries(
            clips: scanned.singleAdded, rootKey: "", known: &known, summary: &summary)
        added += makeConvertedEntries(clips: scanned.singleConverted, known: &known, summary: &summary)
        summary.skipped += scanned.skipped

        entries += added
        importSummary = summary
        for entry in added where entry.status == .pending {
            beginAnalysis(of: entry.id)
        }
        if selection.isEmpty, let first = added.first {
            selection = [first.id]
            loadPreviewForSelection()
        }
        if isConverting {
            for entry in added where entry.status == .pending {
                if isDirectCardItem(entry.id) {
                    directBacklog.append(entry.id)
                } else {
                    enqueue([entry])
                }
            }
            pumpDirectBacklog()
        }
        scheduleQueueSave()
    }

    private func makeEntries(
        clips: [FolderClip], rootKey: String, known: inout Set<String>, summary: inout ImportSummary
    ) -> [QueueEntry] {
        let fresh = clips.filter { known.insert($0.url.standardizedFileURL.path).inserted }
        let grouped = Dictionary(grouping: fresh) { clip in
            rootKey + "|" + (clip.relativePath as NSString).deletingLastPathComponent
        }
        var result: [QueueEntry] = []
        for (_, group) in grouped.sorted(by: { $0.key < $1.key }) {
            for recording in SplitRecording.group(group.map(part)) {
                guard let first = recording.parts.first else { continue }
                let item = QueueItem(
                    source: first.url, parts: recording.parts.dropFirst().map(\.url))
                var entry = QueueEntry(item: item)
                let directory = (group.first?.relativePath as NSString?)?.deletingLastPathComponent ?? ""
                setLocation(EntryLocation(relativeDirectory: directory), for: item.id)
                entry.analysisPhase = .waiting
                result.append(entry)
                summary.added += 1
            }
        }
        return result
    }

    private func makeConvertedEntries(
        clips: [FolderClip], known: inout Set<String>, summary: inout ImportSummary
    ) -> [QueueEntry] {
        var result: [QueueEntry] = []
        for clip in clips where known.insert(clip.url.standardizedFileURL.path).inserted {
            var item = QueueItem(source: clip.url)
            item.status = .alreadyConverted
            var entry = QueueEntry(item: item)
            entry.analysisPhase = .waiting
            setLocation(
                EntryLocation(relativeDirectory: (clip.relativePath as NSString).deletingLastPathComponent),
                for: item.id)
            result.append(entry)
            summary.alreadyConverted += 1
        }
        return result
    }

    private func part(_ clip: FolderClip) -> RecordingPart {
        let values = try? clip.url.resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey])
        return RecordingPart(
            url: clip.url,
            size: Int64(values?.fileSize ?? 0),
            modified: values?.contentModificationDate,
            formatSignature: clip.url.pathExtension.lowercased())
    }

    func presentAddFiles() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.title = String(localized: "Add Files")
        panel.prompt = String(localized: "Add")
        panel.allowedContentTypes = supportedContentTypes()
        if panel.runModal() == .OK {
            importURLs(panel.urls)
        }
    }

    func presentImportFolder() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.title = String(localized: "Import Folder")
        panel.prompt = String(localized: "Import")
        if panel.runModal() == .OK {
            importURLs(panel.urls)
        }
    }

    func confirmFirstDestination() {
        let alert = NSAlert()
        alert.messageText = String(localized: "Save converted videos to Movies/Temperline?")
        alert.informativeText = String(localized: "Temperline remembers this folder. You can change it at any time.")
        alert.addButton(withTitle: String(localized: "Use Movies/Temperline"))
        alert.addButton(withTitle: String(localized: "Choose Another Folder…"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        switch alert.runModal() {
        case .alertFirstButtonReturn:
            destination = AppPaths.defaultDestination
            refreshAlreadyConverted()
        case .alertSecondButtonReturn:
            presentDestinationChooser()
        default:
            break
        }
    }

    @discardableResult
    func presentDestinationChooser() -> Bool {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.directoryURL = FileManager.default.fileExists(atPath: destination.path)
            ? destination : destination.deletingLastPathComponent()
        panel.title = String(localized: "Choose Output Folder")
        panel.prompt = String(localized: "Choose")
        if panel.runModal() == .OK, let url = panel.url {
            destination = url
            refreshAlreadyConverted()
            return true
        }
        return false
    }

    func presentCardLocationChooser() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.directoryURL = cardSheet.location
        panel.title = String(localized: "Choose Save Location")
        panel.prompt = String(localized: "Choose")
        if panel.runModal() == .OK, let url = panel.url {
            cardSheet.location = url
            cardSheet.availableSpace = DiskSpace.available(at: url)
        }
    }

    private func supportedContentTypes() -> [UTType] {
        let extensions = ["mpg", "mpeg", "vob", "mod", "m2p"]
        let types = extensions.compactMap { UTType(filenameExtension: $0) }
        return types.isEmpty ? [.movie] : types
    }

    func removeSelected() {
        guard !selection.isEmpty else { return }
        removeEntries(selection)
    }

    func openEntry(_ id: UUID) {
        guard let entry = entry(id) else { return }
        if case .finished(let output) = entry.status {
            NSWorkspace.shared.open(output.url)
        }
    }

    func separate(_ id: UUID) {
        guard let index = index(of: id) else { return }
        let entry = entries[index]
        guard !entry.item.parts.isEmpty, !entry.isActive else { return }
        guard !(isConverting && runItemIDs.contains(id)) else { return }
        let location = location(for: id)
        var replacements: [QueueEntry] = []
        for url in entry.item.allSources {
            var item = QueueItem(source: url, settings: entry.item.settings)
            item.status = entry.status == .alreadyConverted ? .alreadyConverted : .pending
            let replacement = QueueEntry(item: item)
            replacements.append(replacement)
        }
        entries.remove(at: index)
        entries.insert(contentsOf: replacements, at: index)
        selection.remove(id)
        for replacement in replacements {
            setLocation(location, for: replacement.id)
            beginAnalysis(of: replacement.id)
        }
        scheduleQueueSave()
    }

    func retry(_ id: UUID) {
        guard let index = index(of: id) else { return }
        entries[index].item.status = .pending
        beginAnalysis(of: id)
        scheduleQueueSave()
        guard isConverting else { return }
        if isDirectCardItem(id) {
            if !directBacklog.contains(id) { directBacklog.append(id) }
            pumpDirectBacklog()
        } else {
            enqueue([entries[index]])
        }
    }

    func includeConverted(_ id: UUID) {
        guard let index = index(of: id) else { return }
        entries[index].item.status = .pending
        beginAnalysis(of: id)
        scheduleQueueSave()
    }

    func refreshAlreadyConverted() {
        for index in entries.indices where entries[index].status == .alreadyConverted {
            let clip = FolderClip(url: entries[index].url, relativePath: entries[index].url.lastPathComponent)
            if !FolderScanner.isAlreadyConverted(clip, output: destination) {
                entries[index].item.status = .pending
                beginAnalysis(of: entries[index].id)
            }
        }
    }
}
