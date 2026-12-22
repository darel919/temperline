// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMonitor

struct MonitorReadout: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        Button {
            model.monitorPopoverShown.toggle()
        } label: {
            HStack(spacing: 10) {
                if let reading = model.monitorReading {
                    readout("CPU", Formatters.percent(reading.cpuPercent))
                    if let gpu = reading.gpuPercent {
                        readout("GPU", Formatters.percent(gpu))
                    }
                    Text(reading.heat.label)
                        .foregroundStyle(reading.heat.tint)
                } else {
                    Text("Measuring…").foregroundStyle(.secondary)
                }
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("System monitor")
        .popover(isPresented: $model.monitorPopoverShown, arrowEdge: .bottom) {
            MonitorPopover()
        }
    }

    private func readout(_ label: String, _ value: String) -> some View {
        HStack(spacing: 3) {
            Text(label).foregroundStyle(.secondary)
            Text(value).monospacedDigit()
        }
        .font(.caption)
    }
}

struct MonitorPopover: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Last 60 seconds").font(.headline)
            MonitorGraph(readings: model.monitorHistory.readings)
                .frame(height: 110)
            HStack(spacing: 14) {
                legend("CPU", colour: .accentColor)
                if model.monitorHistory.readings.contains(where: { $0.gpuPercent != nil }) {
                    legend("GPU", colour: .green)
                }
            }
            .font(.caption)
            if let speed = model.speedText {
                Text(speed).font(.callout.monospacedDigit())
            }
            if let clips = model.activeClipsText {
                Text(clips).font(.callout)
            }
            if let reading = model.monitorReading {
                HStack(spacing: 14) {
                    Text(
                        String(
                            format: String(localized: "Temperline uses %@"),
                            Formatters.bytes(Int64(reading.memoryBytes))))
                    if let temperature = reading.temperatureCelsius {
                        Text(String(format: String(localized: "%@ °C"), String(format: "%.0f", temperature)))
                    }
                    Text(reading.heat.label)
                }
                .font(.caption)
                .foregroundStyle(.secondary)
            }
        }
        .padding(14)
        .frame(width: 300)
    }

    private func legend(_ title: String, colour: Color) -> some View {
        HStack(spacing: 4) {
            Circle().fill(colour).frame(width: 6, height: 6)
            Text(title)
        }
    }
}

struct MonitorGraph: View {
    let readings: [SystemReading]

    var body: some View {
        Canvas { context, size in
            for fraction in [0.25, 0.5, 0.75] {
                var line = Path()
                let y = size.height * fraction
                line.move(to: CGPoint(x: 0, y: y))
                line.addLine(to: CGPoint(x: size.width, y: y))
                context.stroke(line, with: .color(.secondary.opacity(0.15)), lineWidth: 0.5)
            }
            draw(values: readings.map(\.cpuPercent), in: context, size: size, colour: .accentColor)
            if readings.contains(where: { $0.gpuPercent != nil }) {
                draw(
                    values: readings.map { $0.gpuPercent ?? 0 }, in: context, size: size,
                    colour: .green)
            }
        }
        .background(.quaternary.opacity(0.25), in: RoundedRectangle(cornerRadius: 6))
        .accessibilityElement()
        .accessibilityLabel(Text("CPU and GPU history"))
    }

    private func draw(
        values: [Double], in context: GraphicsContext, size: CGSize, colour: Color
    ) {
        guard values.count > 1 else { return }
        var path = Path()
        let slot = size.width / CGFloat(SystemHistory.capacity - 1)
        let start = CGFloat(SystemHistory.capacity - values.count)
        for (index, value) in values.enumerated() {
            let x = (start + CGFloat(index)) * slot
            let y = size.height * (1 - CGFloat(min(max(value, 0), 100) / 100))
            if index == 0 {
                path.move(to: CGPoint(x: x, y: y))
            } else {
                path.addLine(to: CGPoint(x: x, y: y))
            }
        }
        context.stroke(path, with: .color(colour), lineWidth: 1.5)
    }
}

extension HeatLevel {
    var label: String {
        switch self {
        case .cool: String(localized: "Cool")
        case .warm: String(localized: "Warm")
        case .hot: String(localized: "Hot")
        case .critical: String(localized: "Critical")
        }
    }

    var tint: Color {
        switch self {
        case .cool: .secondary
        case .warm: .orange
        case .hot: .red
        case .critical: .red
        }
    }
}
