// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMedia

struct QueueSidebar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        List(selection: $model.selection) {
            ForEach(model.entries) { entry in
                QueueRow(entry: entry)
                    .tag(entry.id)
                    .contextMenu { QueueRowMenu(entry: entry) }
                    .simultaneousGesture(
                        TapGesture(count: 2).onEnded { model.openEntry(entry.id) })
            }
            .onMove { source, destination in
                model.entries.move(fromOffsets: source, toOffset: destination)
                model.scheduleQueueSave()
            }
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .bottom, spacing: 0) { footer }
        .accessibilityLabel("Clip queue")
    }

    @ViewBuilder private var footer: some View {
        if let summary = model.importSummary {
            Text(summary.localizedText)
                .font(.caption)
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(.bar)
        }
    }
}

struct QueueRowMenu: View {
    @Environment(AppModel.self) private var model
    let entry: QueueEntry

    var body: some View {
        switch entry.status {
        case .finished(let output):
            Button("Open Result") { NSWorkspace.shared.open(output.url) }
            Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([output.url]) }
        default:
            Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([entry.url]) }
        }
        if entry.isRepeatable {
            Button("Convert Again") {
                model.convert([entry.id])
            }
            .disabled(model.isConverting)
        }
        if entry.status == .alreadyConverted {
            Button("Include in Conversion") { model.includeConverted(entry.id) }
        }
        if case .failed = entry.status {
            Button("Retry") { model.retry(entry.id) }
        }
        if !entry.item.parts.isEmpty {
            Button("Separate") { model.separate(entry.id) }
                .disabled(
                    entry.isActive || (model.isConverting && model.runItemIDs.contains(entry.id)))
        }
        Divider()
        Button("Remove", role: .destructive) { model.removeEntries([entry.id]) }
    }
}

struct QueueRow: View {
    @Environment(AppModel.self) private var model
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let entry: QueueEntry

    var body: some View {
        HStack(spacing: 10) {
            thumbnail
            VStack(alignment: .leading, spacing: 2) {
                Text(entry.url.lastPathComponent)
                    .lineLimit(1)
                    .truncationMode(.middle)
                if !subtitle.isEmpty {
                    Text(subtitle)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                if showsProgress {
                    ProgressView(value: entry.progress ?? 0)
                        .progressViewStyle(.linear)
                        .controlSize(.small)
                }
                if case .failed(let message) = entry.status {
                    HStack(spacing: 4) {
                        Text(message)
                            .font(.caption)
                            .foregroundStyle(.red)
                            .lineLimit(2)
                        Button("Retry") { model.retry(entry.id) }
                            .buttonStyle(.link)
                            .font(.caption)
                    }
                }
            }
            Spacer(minLength: 2)
            trailing
        }
        .padding(.vertical, 3)
        .animation(reduceMotion ? nil : .default, value: entry.status)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibilityLabel)
    }

    private var showsProgress: Bool {
        switch entry.status {
        case .running, .paused: return true
        default: return false
        }
    }

    private var subtitle: String {
        var parts: [String] = []
        switch entry.status {
        case .alreadyConverted:
            parts.append(String(localized: "Already converted"))
        case .running:
            parts.append(String(localized: "Converting"))
            if let progress = entry.progress {
                parts.append(Formatters.percent(progress))
            }
        case .paused(let reason):
            parts.append(entry.pauseDetail ?? reason.explanation)
            if let progress = entry.progress {
                parts.append(Formatters.percent(progress))
            }
        case .finished(let output):
            parts.append(String(localized: "Done"))
            if output.repairedDamage == true {
                parts.append(String(localized: "Some damaged frames were repaired"))
            }
        case .cancelled:
            parts.append(String(localized: "Stopped"))
        case .pending, .failed:
            if entry.analysisPhase.isRunning || entry.analysisPhase == .waiting {
                parts.append(String(localized: "Analysing…"))
            }
        }
        if entry.info?.scan == .progressive {
            parts.append(String(localized: "Already progressive"))
        }
        if !partsText.isEmpty {
            parts.append(partsText)
        }
        let facts = model.standardAndShape(for: entry)
        if !facts.isEmpty {
            parts.append(facts)
        }
        return parts.joined(separator: " · ")
    }

    private var partsText: String {
        guard entry.duration > 0 else { return "" }
        let count = entry.item.parts.count + 1
        let duration = Formatters.duration(entry.outputDuration)
        return count == 1
            ? duration
            : String(format: String(localized: "%lld parts · %@"), Int64(count), duration)
    }

    @ViewBuilder private var trailing: some View {
        switch entry.status {
        case .running:
            if let rate = entry.rate, rate > 1 {
                Text("\(Int(rate.rounded()))")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
                    .accessibilityLabel(
                        String(format: String(localized: "%lld frames per second"), Int64(rate)))
            } else {
                ProgressView().controlSize(.small)
            }
        case .paused:
            Image(systemName: "pause.circle.fill")
                .foregroundStyle(.orange)
                .accessibilityLabel(Text("Paused"))
        case .finished:
            Image(systemName: "checkmark.circle.fill")
                .foregroundStyle(.green)
                .accessibilityLabel(Text("Done"))
        case .failed:
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.red)
                .accessibilityLabel(Text("Failed"))
        case .alreadyConverted:
            Image(systemName: "checkmark.circle")
                .foregroundStyle(.secondary)
                .accessibilityLabel(Text("Already converted"))
        case .pending:
            if entry.analysisPhase.isRunning || entry.analysisPhase == .waiting {
                ProgressView().controlSize(.small)
            }
        case .cancelled:
            Image(systemName: "stop.circle")
                .foregroundStyle(.secondary)
                .accessibilityLabel(Text("Stopped"))
        }
    }

    @ViewBuilder private var thumbnail: some View {
        Group {
            if let image = entry.thumbnail {
                Image(nsImage: image)
                    .resizable()
                    .aspectRatio(contentMode: .fill)
            } else {
                ZStack {
                    Rectangle().fill(.quaternary)
                    Image(systemName: "film")
                        .foregroundStyle(.secondary)
                }
            }
        }
        .frame(width: 56, height: 42)
        .clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
        .accessibilityHidden(true)
    }

    private var accessibilityLabel: String {
        var parts = [entry.url.lastPathComponent]
        switch entry.status {
        case .alreadyConverted: parts.append(String(localized: "Already converted"))
        case .running: parts.append(String(localized: "Converting"))
        case .paused(let reason): parts.append(entry.pauseDetail ?? reason.explanation)
        case .finished(let output):
            parts.append(String(localized: "Done"))
            if output.repairedDamage == true {
                parts.append(String(localized: "Some damaged frames were repaired"))
            }
        case .failed(let message): parts.append(message)
        case .cancelled: parts.append(String(localized: "Stopped"))
        case .pending: parts.append(String(localized: "Waiting"))
        }
        if entry.duration > 0 { parts.append(Formatters.duration(entry.duration)) }
        let facts = model.standardAndShape(for: entry)
        if !facts.isEmpty { parts.append(facts) }
        return parts.joined(separator: ", ")
    }
}

extension PauseReason {
    var explanation: String {
        switch self {
        case .governor: String(localized: "Waiting for the Mac")
        case .previewPriority: String(localized: "Preview is playing")
        case .cardRemoved: String(localized: "Insert the card to continue")
        case .outputUnavailable: String(localized: "Waiting for the output folder")
        case .diskFull:
            String(localized: "There isn't enough space on the output drive. Free up space, then resume.")
        case .lowPower: String(localized: "Low Power Mode")
        case .memoryPressure: String(localized: "Memory pressure")
        case .thermal: String(localized: "Letting your Mac cool down")
        }
    }
}

extension ImportSummary {
    var localizedText: String {
        var parts: [String] = []
        parts.append(
            added == 1
                ? String(localized: "1 clip added")
                : String(format: String(localized: "%lld clips added"), Int64(added)))
        if skipped > 0 {
            parts.append(
                skipped == 1
                    ? String(localized: "1 file skipped")
                    : String(format: String(localized: "%lld files skipped"), Int64(skipped)))
        }
        if alreadyConverted > 0 {
            parts.append(
                alreadyConverted == 1
                    ? String(localized: "1 already converted")
                    : String(format: String(localized: "%lld already converted"), Int64(alreadyConverted)))
        }
        return parts.joined(separator: ", ")
    }
}
