// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

public struct FieldOrderResult: Sendable, Equatable, Codable {
    public var scan: ScanType
    public var source: ScanSource
    public var confidence: Double

    public init(scan: ScanType, source: ScanSource, confidence: Double) {
        self.scan = scan
        self.source = source
        self.confidence = confidence
    }
}
