// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineEngine
import TemperlineMPEG

public struct BatchItem: Sendable, Identifiable {
    public let id: UUID
    public var request: ConversionRequest

    public init(id: UUID, request: ConversionRequest) {
        self.id = id
        self.request = request
    }
}

public enum BatchEvent: Sendable {
    case started(UUID)
    case progress(UUID, ConversionProgress, framesPerSecond: Double)
    case paused(UUID, GovernorReason)
    case resumed(UUID)
    case finished(UUID, ConversionResult)
    case failed(UUID, any Error)
    case cancelled(UUID)
    case governor(GovernorDecision, running: Int, framesPerSecond: Double)
    case drained
}

public actor BatchConverter {
    static let diskReserve: Int64 = 256 * 1024 * 1024

    private struct Running {
        var task: Task<Void, Never>
        var gate: PauseGate
        var order: Int
        var directory: URL
        var frames = 0
        var lastFrames = 0
    }

    private let context: MetalContext
    private let events: @Sendable (BatchEvent) -> Void
    private let diskCapacity: @Sendable (URL) -> Int64?
    private var waiting: [BatchItem] = []
    private var running: [UUID: Running] = [:]
    private var history = GovernorHistory()
    private var ticker: Task<Void, Never>?
    private var order = 0
    private var preview = PreviewActivity.paused
    private var memory = MemoryPressure.normal
    private var framesPerSecond = 0.0
    private var diskHasRoom = true
    private var memorySource: (any DispatchSourceMemoryPressure)?

    public init(
        context: MetalContext,
        diskCapacity: @escaping @Sendable (URL) -> Int64? = { DiskSpace.available(at: $0) },
        events: @escaping @Sendable (BatchEvent) -> Void
    ) {
        self.context = context
        self.diskCapacity = diskCapacity
        self.events = events
    }

    public func enqueue(_ items: [BatchItem]) {
        waiting += items
        startTicking()
        fill()
    }

    public func setPreview(_ activity: PreviewActivity) {
        preview = activity
    }

    public func remove(_ id: UUID) {
        waiting.removeAll { $0.id == id }
        guard let job = running[id] else { return }
        job.task.cancel()
        job.gate.resume()
    }

    public func stop() async {
        waiting.removeAll()
        let tasks = running.values.map { job in
            job.task.cancel()
            job.gate.resume()
            return job.task
        }
        for task in tasks { await task.value }
    }

    private func fill() {
        while !waiting.isEmpty && activeCount < history.target && diskHasRoom {
            start(waiting.removeFirst())
        }
    }

    private var activeCount: Int {
        running.values.filter { !$0.gate.isPaused }.count
    }

    private func start(_ item: BatchItem) {
        let gate = PauseGate()
        let job = ConversionJob(context: context, gate: gate)
        order += 1
        let task = Task { await perform(item, with: job) }
        running[item.id] = Running(
            task: task, gate: gate, order: order, directory: item.request.outputDirectory)
        events(.started(item.id))
    }

    private func perform(_ item: BatchItem, with job: ConversionJob) async {
        let (updates, continuation) = AsyncStream.makeStream(
            of: ConversionProgress.self, bufferingPolicy: .bufferingNewest(1))
        let forward = Task { for await progress in updates { record(item.id, progress) } }
        let outcome: BatchEvent
        do {
            outcome = .finished(item.id, try await job.run(item.request) { continuation.yield($0) })
        } catch is CancellationError {
            outcome = .cancelled(item.id)
        } catch {
            outcome = .failed(item.id, error)
        }
        continuation.finish()
        await forward.value
        events(outcome)
        complete(item.id)
    }

    private func record(_ id: UUID, _ progress: ConversionProgress) {
        running[id]?.frames = progress.framesDone
        events(.progress(id, progress, framesPerSecond: framesPerSecond))
    }

    private func complete(_ id: UUID) {
        running[id] = nil
        fill()
        guard running.isEmpty && waiting.isEmpty else { return }
        ticker?.cancel()
        ticker = nil
        memorySource?.cancel()
        memorySource = nil
        history = GovernorHistory()
        events(.drained)
    }

    private func startTicking() {
        guard ticker == nil else { return }
        watchMemory()
        ticker = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                await self?.tick()
            }
        }
    }

    private func watchMemory() {
        let source = DispatchSource.makeMemoryPressureSource(eventMask: [.normal, .warning, .critical])
        source.setEventHandler { [weak self, weak source] in
            guard let event = source?.data else { return }
            let level: MemoryPressure = event.contains(.critical) ? .critical : (event.contains(.warning) ? .warning : .normal)
            Task { await self?.setMemory(level) }
        }
        source.activate()
        memorySource = source
    }

    private func setMemory(_ level: MemoryPressure) {
        memory = level
    }

    private func tick() {
        framesPerSecond = running.values.reduce(0) { $0 + Double($1.frames - $1.lastFrames) }
        running = running.mapValues { job in
            var job = job
            job.lastFrames = job.frames
            return job
        }
        let directories = Set(waiting.map(\.request.outputDirectory) + running.values.map(\.directory))
        diskHasRoom = Self.diskHasRoom(in: directories, capacity: diskCapacity, reserve: Self.diskReserve)
        let signals = GovernorSignals(
            thermal: ThermalLevel(ProcessInfo.processInfo.thermalState), memory: memory,
            lowPowerMode: ProcessInfo.processInfo.isLowPowerModeEnabled, preview: preview,
            totalFramesPerSecond: framesPerSecond, diskHasRoom: diskHasRoom)
        let now = ProcessInfo.processInfo.systemUptime
        history.now = now
        let decision = Governor.decide(signals: signals, history: history)
        history = Governor.applying(decision, signals: signals, to: history, at: now)
        apply(decision)
        events(.governor(decision, running: activeCount, framesPerSecond: framesPerSecond))
    }

    private func apply(_ decision: GovernorDecision) {
        let ordered = running.sorted { $0.value.order < $1.value.order }
        let active = ordered.filter { !$0.value.gate.isPaused }.map(\.key)
        for id in Governor.clipsToPause(running: active, target: decision.target) {
            running[id]?.gate.pause()
            events(.paused(id, decision.reason))
        }
        var spare = decision.target - activeCount
        for (id, job) in ordered where spare > 0 && job.gate.isPaused {
            job.gate.resume()
            events(.resumed(id))
            spare -= 1
        }
        fill()
    }

    static func diskHasRoom(
        in directories: Set<URL>,
        capacity: (URL) -> Int64?,
        reserve: Int64
    ) -> Bool {
        for directory in directories {
            guard let available = capacity(directory) else { continue }
            if available < reserve { return false }
        }
        return true
    }
}
