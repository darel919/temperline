// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

public struct ManualAdjustment: Sendable, Equatable, Codable {
    public var autoColour: Bool
    public var amount: Float
    public var brightness: Float
    public var contrast: Float
    public var warmth: Float
    public var colour: Float

    public init(
        autoColour: Bool,
        amount: Float = 1,
        brightness: Float = 0,
        contrast: Float = 0,
        warmth: Float = 0,
        colour: Float = 0
    ) {
        self.autoColour = autoColour
        self.amount = amount
        self.brightness = brightness
        self.contrast = contrast
        self.warmth = warmth
        self.colour = colour
    }

    public static let neutral = ManualAdjustment(autoColour: true)

    public var isNeutral: Bool {
        self == .neutral
    }

    public var hasSliderAdjustment: Bool {
        brightness != 0 || contrast != 0 || warmth != 0 || colour != 0
    }
}
