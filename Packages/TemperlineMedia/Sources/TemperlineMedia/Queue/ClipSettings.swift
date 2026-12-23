// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct ClipSettings: Codable, Sendable, Equatable, Hashable {
    public enum FieldOrder: String, Codable, Sendable, CaseIterable {
        case automatic
        case topFirst
        case bottomFirst
    }

    public enum Shape: String, Codable, Sendable, CaseIterable {
        case automatic
        case fourByThree
        case sixteenByNine
    }

    public var fieldOrder: FieldOrder
    public var shape: Shape
    public var autoColour: Bool
    public var amount: Double
    public var brightness: Double
    public var contrast: Double
    public var warmth: Double
    public var colour: Double
    public var trim: TrimRange?

    public init(
        fieldOrder: FieldOrder = .automatic,
        shape: Shape = .automatic,
        autoColour: Bool = true,
        amount: Double = 100,
        brightness: Double = 0,
        contrast: Double = 0,
        warmth: Double = 0,
        colour: Double = 0
    ) {
        self.fieldOrder = fieldOrder
        self.shape = shape
        self.autoColour = autoColour
        self.amount = amount
        self.brightness = brightness
        self.contrast = contrast
        self.warmth = warmth
        self.colour = colour
    }

    public static let `default` = ClipSettings()
}
