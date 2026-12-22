// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct PreviewPane: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        GeometryReader { proxy in
            ZStack {
                Color.black
                PreviewSurface(holder: model.previewSurface, divider: model.dividerFraction)
                    .accessibilityHidden(true)
                if let entry = model.selectedEntry {
                    if entry.analysis == nil {
                        placeholder(
                            title: String(localized: "Analysing…"),
                            icon: "sparkle.magnifyingglass", spinner: true)
                    } else {
                        labels
                        DividerHandle(width: proxy.size.width)
                        if model.previewReduced { reducedLabel }
                    }
                } else {
                    placeholder(
                        title: String(localized: "Select a clip to preview"), icon: "play.rectangle",
                        spinner: false)
                }
            }
        }
        .background(Color.black)
    }

    private var labels: some View {
        VStack {
            HStack {
                Text("Before")
                Spacer()
                Text("After")
            }
            .font(.caption.weight(.medium))
            .foregroundStyle(.white)
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .background(.black.opacity(0.35), in: Capsule())
            .padding(12)
            Spacer()
        }
    }

    private var reducedLabel: some View {
        VStack {
            Spacer()
            HStack {
                Label("Preview reduced", systemImage: "speedometer")
                    .font(.caption)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(.black.opacity(0.5), in: Capsule())
                    .foregroundStyle(.white)
                Spacer()
            }
            .padding(12)
        }
    }

    private func placeholder(title: String, icon: String, spinner: Bool) -> some View {
        ZStack {
            Color.black
            VStack(spacing: 10) {
                if spinner {
                    ProgressView().controlSize(.small)
                } else {
                    Image(systemName: icon)
                        .font(.system(size: 30, weight: .light))
                        .foregroundStyle(.secondary)
                }
                Text(title).foregroundStyle(.secondary)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

struct DividerHandle: View {
    @Environment(AppModel.self) private var model
    let width: CGFloat

    var body: some View {
        GeometryReader { proxy in
            ZStack {
                Rectangle()
                    .fill(.white.opacity(0.9))
                    .frame(width: 1.5)
                    .position(x: width * model.dividerFraction, y: proxy.size.height / 2)
                handle
                    .position(x: width * model.dividerFraction, y: proxy.size.height / 2)
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { value in
                        model.dividerFraction = min(max(value.location.x / max(width, 1), 0.05), 0.95)
                    }
            )
            .accessibilityElement()
            .accessibilityLabel(Text("Before and after divider"))
            .accessibilityValue(
                Text(
                    String(
                        format: String(localized: "%lld percent after"),
                        Int64((model.dividerFraction * 100).rounded()))))
            .accessibilityAdjustableAction { direction in
                switch direction {
                case .increment: model.adjustDivider(by: 0.05)
                case .decrement: model.adjustDivider(by: -0.05)
                @unknown default: break
                }
            }
            .accessibilityHint(Text("Use Option with the arrow keys to adjust"))
        }
    }

    private var handle: some View {
        ZStack {
            Capsule()
                .fill(.regularMaterial)
                .frame(width: 28, height: 44)
                .overlay(Capsule().strokeBorder(.white.opacity(0.5), lineWidth: 0.5))
            HStack(spacing: 2) {
                Image(systemName: "chevron.left")
                Image(systemName: "chevron.right")
            }
            .font(.caption2.weight(.bold))
            .foregroundStyle(.secondary)
        }
        .shadow(radius: 3)
    }
}
