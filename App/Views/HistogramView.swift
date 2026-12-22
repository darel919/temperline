// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMedia

struct HistogramView: View {
    let histogram: Histogram?
    let original: Histogram?

    var body: some View {
        Canvas { context, size in
            guard let histogram else { return }
            let peak = Double(
                max(
                    histogram.luma.max() ?? 1,
                    histogram.red.max() ?? 1,
                    histogram.green.max() ?? 1,
                    histogram.blue.max() ?? 1,
                    original?.luma.max() ?? 1))
            let scale = peak > 0 ? peak : 1
            if let original {
                stroke(context: context, bins: original.luma, size: size, scale: scale, colour: .white.opacity(0.35), width: 1)
            }
            fill(context: context, bins: histogram.luma, size: size, scale: scale, colour: .white.opacity(0.12))
            stroke(context: context, bins: histogram.red, size: size, scale: scale, colour: .red.opacity(0.8), width: 1)
            stroke(context: context, bins: histogram.green, size: size, scale: scale, colour: .green.opacity(0.8), width: 1)
            stroke(context: context, bins: histogram.blue, size: size, scale: scale, colour: .blue.opacity(0.8), width: 1)
        }
        .frame(height: 84)
        .background(.quaternary.opacity(0.35), in: RoundedRectangle(cornerRadius: 6))
        .overlay {
            if histogram == nil {
                Text("No histogram yet")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(Text("Colour histogram"))
    }

    private func path(bins: [Int], size: CGSize, scale: Double) -> Path {
        var path = Path()
        guard !bins.isEmpty else { return path }
        let step = size.width / CGFloat(bins.count - 1)
        for index in bins.indices {
            let value = Double(bins[index]) / scale
            let point = CGPoint(x: CGFloat(index) * step, y: size.height * (1 - CGFloat(min(value, 1))))
            if index == 0 {
                path.move(to: point)
            } else {
                path.addLine(to: point)
            }
        }
        return path
    }

    private func stroke(
        context: GraphicsContext, bins: [Int], size: CGSize, scale: Double, colour: Color,
        width: CGFloat
    ) {
        context.stroke(path(bins: bins, size: size, scale: scale), with: .color(colour), lineWidth: width)
    }

    private func fill(
        context: GraphicsContext, bins: [Int], size: CGSize, scale: Double, colour: Color
    ) {
        var filled = path(bins: bins, size: size, scale: scale)
        filled.addLine(to: CGPoint(x: size.width, y: size.height))
        filled.addLine(to: CGPoint(x: 0, y: size.height))
        filled.closeSubpath()
        context.fill(filled, with: .color(colour))
    }
}
