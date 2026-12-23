// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Observation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMedia
import TemperlineMPEG
import TemperlineMonitor

@MainActor
@Observable
final class AppModel {
    var entries: [QueueEntry] = []
    var selection: Set<UUID> = [] {
        didSet {
            if selection != oldValue { selectionChanged() }
        }
    }
    var importSummary: ImportSummary?
    var importNotice: String?

    var preferences: Preferences
    var inspectorShown: Bool {
        get { preferences.inspectorShown }
        set { updatePreferences { $0.inspectorShown = newValue } }
    }

    var outputSettings: OutputSettings {
        get { preferences.outputSettings }
        set { updatePreferences { $0.outputSettings = newValue } }
    }

    var destination: URL {
        get {
            if let path = preferences.destinationPath { return URL(fileURLWithPath: path) }
            return AppPaths.defaultDestination
        }
        set {
            updatePreferences { $0.destinationPath = newValue.path }
        }
    }

    var metalContext: MetalContext?
    var batch: BatchConverter?
    var isConverting = false
    var runningCount = 0
    var framesPerSecond = 0.0
    var totalFraction = 0.0
    var governorNote: GovernorReason?
    var outputMissing = false
    var finishedInRun = 0
    var recentIssues: [String] = []
    var sleepPreventer: SleepPreventer?
    var notificationSent = false

    let previewSurface = PreviewSurfaceHolder()
    var preview: PreviewPlayer?
    var isPlaying = false
    var previewStabilising = false
    var previewReduced = false
    var dividerFraction = 0.5
    var playheadSeconds = 0.0
    var histogram: Histogram?
    var histogramOriginal: Histogram?

    var monitorReading: SystemReading?
    var monitorHistory = SystemHistory()
    var monitorPopoverShown = false

    var cardWatcher: CardWatcher?
    var activeCard: Card?
    var cardSheetShown = false
    var cardSheet = CardSheetState()
    var cardBanner: CardBannerState?
    var cardSession: CardSession?
    var cardFormatOffer: CardFormatOffer?
    var formatConfirmation: CardFormatConfirmation?
    var cardCopyTask: Task<Void, Never>?
    var cardCopySuspended = false
    var cardMissing = false
    var resumeAfterCard = false
    var directBacklog: [UUID] = []
    var cardSuspendedIDs: Set<UUID> = []
    var cardRunning: Set<UUID> = []
    var runItemIDs: Set<UUID> = []
    var formatOfferDeclined = false

    var alert: TemperlineAlert?
    let updates = UpdateModel()

    let analysisGate = AnalysisGate(limit: 2)
    let clipCache = ClipCache(directory: AppPaths.support.appendingPathComponent("Clips", isDirectory: true))
    var locations: [UUID: EntryLocation] = [:]
    var analysisTasks: [UUID: Task<Void, Never>] = [:]
    var queueSaveTask: Task<Void, Never>?
    var playheadTask: Task<Void, Never>?
    var previewUpdateTask: Task<Void, Never>?
    var exportedPreviewBusy = false
    var monitorTask: Task<Void, Never>?
    var previewLoadedURL: URL?
    var previewedID: UUID?
    var cardSuspend = false
    var keyboardMonitor: KeyboardShortcutMonitor?

    init() {
        preferences = PreferencesStore.load()
        let loaded = QueuePersistence().load()
        locations = loaded.locations
        entries = loaded.document.items.map { QueueEntry(item: $0) }
        cardSession = CardSessionStore.load()
        Task.detached(priority: .background) { [clipCache] in clipCache.prune() }
        previewSurface.onReady = { [weak self] sinks in
            self?.attachPreview(sinks)
        }
        Task { await start() }
    }

    private func start() async {
        entries = entries.map { entry in
            var entry = entry
            let location = locations[entry.id] ?? EntryLocation()
            let reachable = location.outputBase.map(OutputLocation.isReachable) ?? true
            if case .paused(.outputUnavailable) = entry.status, reachable {
                entry.item.status = .pending
                entry.pauseReason = nil
            }
            guard case .pending = entry.status else { return entry }
            if !reachable {
                entry.item.status = .paused(.outputUnavailable)
                entry.pauseReason = .outputUnavailable
            } else if !FileManager.default.fileExists(atPath: entry.url.path) {
                if location.cardUUID != nil {
                    entry.item.status = .paused(.cardRemoved)
                    entry.pauseReason = .cardRemoved
                } else if !OutputLocation.isOnMountedVolume(entry.url) {
                    entry.item.status = .paused(.outputUnavailable)
                    entry.pauseReason = .outputUnavailable
                } else {
                    entry.item.status = .failed(TemperlineErrors.sourceUnavailable)
                }
            }
            return entry
        }
        if entries.contains(where: { $0.status == .paused(.outputUnavailable) }) {
            outputMissing = true
            if cardBanner == nil { cardBanner = .outputMissing }
        }
        for entry in entries {
            if case .paused = entry.status { continue }
            beginAnalysis(of: entry.id)
        }
        cleanTemporaryFiles()
        startMonitor()
        startCardWatching()
        refreshCardFormatOffer()
        installKeyboardMonitor()
    }

    private func installKeyboardMonitor() {
        guard keyboardMonitor == nil else { return }
        let monitor = KeyboardShortcutMonitor()
        monitor.onSpace = { [weak self] in self?.togglePlayback() }
        monitor.onStep = { [weak self] frames in self?.stepPreview(by: frames) }
        monitor.onRemove = { [weak self] in self?.removeSelected() }
        monitor.onDeselect = { [weak self] in self?.selection = [] }
        monitor.onDivider = { [weak self] delta in self?.adjustDivider(by: delta) }
        monitor.onMarkIn = { [weak self] in self?.markIn() }
        monitor.onMarkOut = { [weak self] in self?.markOut() }
        monitor.start()
        keyboardMonitor = monitor
    }

    var selectedEntry: QueueEntry? {
        entries.first { selection.contains($0.id) }
            ?? previewedID.flatMap(entry)
            ?? entries.first
    }

    var selectedEntries: [QueueEntry] {
        entries.filter { selection.contains($0.id) }
    }

    func entry(_ id: UUID) -> QueueEntry? {
        entries.first { $0.id == id }
    }

    func index(of id: UUID) -> Int? {
        entries.firstIndex { $0.id == id }
    }

    var conversionTargets: [QueueEntry] {
        let targets = ConversionScope.targets(in: entries.map(\.item), selection: selection)
        let ids = Set(targets.map(\.id))
        return entries.filter { ids.contains($0.id) }
    }

    var estimatedEntries: [QueueEntry] {
        isConverting ? entries.filter { runItemIDs.contains($0.id) } : conversionTargets
    }

    var canConvert: Bool {
        !isConverting && !updates.isInstalling && !conversionTargets.isEmpty
    }

    var hasRunningWork: Bool {
        isConverting || cardCopyTask != nil
    }

    var activeEntries: [QueueEntry] {
        entries.filter(\.isActive)
    }

    var outputRaster: Raster? {
        guard let info = selectedEntry?.info else { return nil }
        return OutputSizing.size(raster: info.raster, shape: info.shape, setting: outputSettings.size)
    }

    var outputFrameRate: Double {
        guard let info = selectedEntry?.info else { return 50 }
        let base = info.frameRate.seconds
        return info.scan == .progressive ? base : base * 2
    }

    func updatePreferences(_ change: (inout Preferences) -> Void) {
        var next = preferences
        change(&next)
        guard next != preferences else { return }
        preferences = next
        PreferencesStore.save(next)
    }

    func present(_ error: Error) {
        alert = TemperlineAlert(title: String(localized: "Something went wrong"), message: TemperlineErrors.message(for: error))
    }

    func presentError(_ message: String, title: String? = nil) {
        alert = TemperlineAlert(
            title: title ?? String(localized: "Something went wrong"), message: message)
    }

    func scheduleQueueSave() {
        queueSaveTask?.cancel()
        queueSaveTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(350))
            guard !Task.isCancelled else { return }
            self?.saveQueueNow()
        }
    }

    func saveQueueNow() {
        QueuePersistence().save(QueueDocument(items: entries.map(\.item)), locations: locations)
        CardSessionStore.save(cardSession)
    }

    func location(for id: UUID) -> EntryLocation {
        locations[id] ?? EntryLocation()
    }

    func setLocation(_ location: EntryLocation, for id: UUID) {
        locations[id] = location
        scheduleQueueSave()
    }

    func removeEntries(_ ids: Set<UUID>) {
        for id in ids {
            analysisTasks[id]?.cancel()
            analysisTasks[id] = nil
            if let batch, isConverting {
                Task { await batch.remove(id) }
            }
        }
        entries.removeAll { ids.contains($0.id) }
        for id in ids {
            locations[id] = nil
        }
        selection.subtract(ids)
        scheduleQueueSave()
        loadPreviewForSelection()
    }

    func cleanTemporaryFiles() {
        var directories = [destination]
        directories += Set(locations.values.compactMap(\.outputBase))
        for location in locations.values where location.cardUUID != nil {
            if let base = location.outputBase {
                directories.append(base.deletingLastPathComponent())
            }
        }
        if let root = cardSession?.outputRoot { directories.append(root) }
        let unique = Set(directories)
        Task.detached(priority: .utility) {
            let cleaner = TemporaryFileCleaner()
            for directory in unique {
                _ = try? cleaner.clean(in: directory, recursive: true)
            }
        }
    }
}
