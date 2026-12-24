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
    public var stabilisation: Double?
    public static let defaultStabilisation = 15.0
    public var remaster: Bool

    public init(
        fieldOrder: FieldOrder = .automatic,
        shape: Shape = .automatic,
        autoColour: Bool = true,
        amount: Double = 100,
        brightness: Double = 0,
        contrast: Double = 0,
        warmth: Double = 0,
        colour: Double = 0,
        remaster: Bool = true
    ) {
        self.fieldOrder = fieldOrder
        self.shape = shape
        self.autoColour = autoColour
        self.amount = amount
        self.brightness = brightness
        self.contrast = contrast
        self.warmth = warmth
        self.colour = colour
        self.remaster = remaster
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        fieldOrder = try container.decode(FieldOrder.self, forKey: .fieldOrder)
        shape = try container.decode(Shape.self, forKey: .shape)
        autoColour = try container.decode(Bool.self, forKey: .autoColour)
        amount = try container.decode(Double.self, forKey: .amount)
        brightness = try container.decode(Double.self, forKey: .brightness)
        contrast = try container.decode(Double.self, forKey: .contrast)
        warmth = try container.decode(Double.self, forKey: .warmth)
        colour = try container.decode(Double.self, forKey: .colour)
        trim = try container.decodeIfPresent(TrimRange.self, forKey: .trim)
        stabilisation = try container.decodeIfPresent(Double.self, forKey: .stabilisation)
        remaster = try container.decodeIfPresent(Bool.self, forKey: .remaster) ?? Self.default.remaster
    }

    private enum CodingKeys: String, CodingKey {
        case fieldOrder, shape, autoColour, amount, brightness, contrast, warmth, colour, trim, stabilisation, remaster
    }

    public static let `default` = ClipSettings()
}
