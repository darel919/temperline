// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import AppKit

@MainActor
public final class PreviewContainerView: NSView {
    private let originalView: SampleBufferHostView
    private let processedView: SampleBufferHostView
    private let mask = CAShapeLayer()
    private var divider: CGFloat = 0.5

    public let sinks: PreviewSinks

    public init() {
        let processed = AVSampleBufferDisplayLayer()
        processed.videoGravity = .resizeAspect
        let original = AVSampleBufferDisplayLayer()
        original.videoGravity = .resizeAspect
        sinks = PreviewSinks(
            processed: processed.sampleBufferRenderer, original: original.sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        processedView = SampleBufferHostView(displayLayer: processed)
        originalView = SampleBufferHostView(displayLayer: original)
        super.init(frame: .zero)
        wantsLayer = true
        layer?.backgroundColor = NSColor.black.cgColor
        addSubview(originalView)
        addSubview(processedView)
        mask.fillColor = NSColor.black.cgColor
        processed.mask = mask
    }

    public required init?(coder: NSCoder) {
        return nil
    }

    public override func layout() {
        super.layout()
        originalView.frame = bounds
        processedView.frame = bounds
        mask.frame = bounds
        updateMask()
    }

    public func setDivider(_ value: Double) {
        divider = CGFloat(min(max(value, 0), 1))
        updateMask()
    }

    private func updateMask() {
        guard bounds.width > 0 else { return }
        let split = bounds.width * divider
        let path = CGMutablePath()
        path.addRect(
            CGRect(x: split, y: 0, width: max(bounds.width - split, 0), height: bounds.height))
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        mask.path = path
        CATransaction.commit()
    }
}

@MainActor
private final class SampleBufferHostView: NSView {
    let displayLayer: AVSampleBufferDisplayLayer

    init(displayLayer: AVSampleBufferDisplayLayer) {
        self.displayLayer = displayLayer
        super.init(frame: .zero)
        wantsLayer = true
        layer = displayLayer
    }

    required init?(coder: NSCoder) {
        return nil
    }
}
