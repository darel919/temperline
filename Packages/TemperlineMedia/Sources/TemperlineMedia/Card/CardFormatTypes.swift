// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct VerifiedCardCopy: Sendable, Hashable, Codable {
    public let cardUUID: String
    public let relativePath: String
    public let size: Int64
    public let copyURL: URL
    public let sha256: String

    public init(
        cardUUID: String,
        relativePath: String,
        size: Int64,
        copyURL: URL,
        sha256: String
    ) {
        self.cardUUID = cardUUID
        self.relativePath = relativePath
        self.size = size
        self.copyURL = copyURL
        self.sha256 = sha256
    }
}

public protocol CopyVerifying: Sendable {
    func verify(_ copy: VerifiedCardCopy) -> Bool
    func original(_ url: URL, matches copy: VerifiedCardCopy) -> Bool
}

public struct SHA256CopyVerifier: CopyVerifying {
    public init() {}

    public func verify(_ copy: VerifiedCardCopy) -> Bool {
        guard FileManager.default.fileExists(atPath: copy.copyURL.path) else { return false }
        guard let hash = try? FileHash.sha256(of: copy.copyURL) else { return false }
        return hash == copy.sha256
    }

    public func original(_ url: URL, matches copy: VerifiedCardCopy) -> Bool {
        (try? FileHash.sha256(of: url)) == copy.sha256
    }
}

public struct CardFormatRequest: Sendable {
    public let card: Card
    public let importedCardIdentity: VolumeIdentity
    public let importedInventory: CardInventory
    public let verifiedCopies: [VerifiedCardCopy]
    public let failedCount: Int
    public let skippedCount: Int
    public let outputFolder: URL
    public let format: CardFormat

    public init(
        card: Card,
        importedCardIdentity: VolumeIdentity,
        importedInventory: CardInventory,
        verifiedCopies: [VerifiedCardCopy],
        failedCount: Int,
        skippedCount: Int,
        outputFolder: URL,
        format: CardFormat
    ) {
        self.card = card
        self.importedCardIdentity = importedCardIdentity
        self.importedInventory = importedInventory
        self.verifiedCopies = verifiedCopies
        self.failedCount = failedCount
        self.skippedCount = skippedCount
        self.outputFolder = outputFolder
        self.format = format
    }
}

public enum CardFormatRefusal: Error, Equatable, LocalizedError {
    case cardChanged
    case internalDrive
    case driveHoldsOutput
    case missingOriginal(String)
    case changedOriginal(String)
    case copyOnSameDrive(String)
    case uncopiedPhotos(Int)
    case uncopiedOtherFiles(Int)
    case newFiles(Int)
    case previousFailures(Int)
    case skippedFiles(Int)
    case diskUnavailable

    public var errorDescription: String? {
        switch self {
        case .cardChanged:
            return "This isn't the same card that was imported."
        case .internalDrive:
            return "This is an internal drive, so it can't be formatted."
        case .driveHoldsOutput:
            return "The output folder is on this drive. Choose another drive for the output first."
        case .missingOriginal(let name):
            return "\(name) has no verified copy on another drive."
        case .changedOriginal(let name):
            return "The copy of \(name) no longer matches the original."
        case .copyOnSameDrive(let name):
            return "The copy of \(name) must be on another drive."
        case .uncopiedPhotos(let count):
            return count == 1
                ? "The card also has 1 photo. Copy it first."
                : "The card also has \(count) photos. Copy them first."
        case .uncopiedOtherFiles(let count):
            return count == 1
                ? "The card has 1 other file. Copy it first."
                : "The card has \(count) other files. Copy them first."
        case .newFiles(let count):
            return count == 1
                ? "There is a new file on the card since the import."
                : "There are \(count) new files on the card since the import."
        case .previousFailures(let count):
            return count == 1
                ? "One recording failed to copy."
                : "\(count) recordings failed to copy."
        case .skippedFiles(let count):
            return count == 1
                ? "One file was skipped."
                : "\(count) files were skipped."
        case .diskUnavailable:
            return "The card's disk couldn't be identified."
        }
    }
}
