// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

struct TemperlineAlert: Identifiable {
    enum Kind {
        case error
        case information
    }

    let id = UUID()
    var kind: Kind = .error
    var title: String
    var message: String
}

enum TemperlineErrors {
    static let notStandardDefinition = String(localized: "Temperline only handles standard-definition video.")
    static let unreadable = String(
        localized: "This file can't be read. It may be damaged or in an unsupported format.")
    static let readFailed = String(
        localized: "This file couldn't be read. Check that its drive or card is still connected.")
    static let copyProtected = String(localized: "This file is copy-protected.")
    static let sourceUnavailable = String(localized: "The original file is no longer available.")
    static let generic = String(localized: "Something went wrong. Try again.")

    static func message(for error: Error) -> String {
        if let media = error as? MediaError {
            switch media {
            case .notStandardDefinition: return notStandardDefinition
            case .unreadable: return unreadable
            case .readFailed: return readFailed
            case .copyProtected: return copyProtected
            }
        }
        if let conversion = error as? ConversionError {
            switch conversion {
            case .sourceMissing: return sourceUnavailable
            case .unsupportedFilmCadence:
                return String(localized: "This looks like film-style video. Temperline can't convert it yet.")
            case .mismatchedParts:
                return String(localized: "The parts of this recording don't match, so they can't be joined.")
            case .writerFailed, .verificationFailed:
                return String(localized: "The conversion couldn't be finished. Try again.")
            case .insufficientSpace:
                return String(localized: "There isn't enough space to convert this recording.")
            }
        }
        if let space = error as? DiskSpaceError {
            switch space {
            case .notEnoughSpace(let volume, let needed, let available):
                return String(
                    localized:
                        "There isn't enough space on \(volume). Free up \(Formatters.bytes(needed - available)), then resume."
                )
            case .unavailable:
                return String(localized: "The output folder isn't available.")
            }
        }
        if let card = error as? CardImportError {
            switch card {
            case .destinationUnavailable:
                return String(localized: "The output folder isn't available.")
            case .notEnoughSpace(let volume, let needed, let available):
                return String(
                    localized:
                        "There isn't enough space on \(volume). Free up \(Formatters.bytes(needed - available)), then resume."
                )
            case .cardRemoved:
                return String(localized: "Insert the card to continue.")
            }
        }
        if let copy = error as? CardCopyError {
            switch copy {
            case .checksumMismatch(let name):
                return String(localized: "\(name) couldn't be copied: the copy didn't match the original.")
            case .cannotCreateTemporaryFile:
                return String(localized: "The copy couldn't be written.")
            case .sourceUnavailable:
                return sourceUnavailable
            case .writeFailed(let name):
                return String(localized: "\(name) couldn't be written.")
            }
        }
        if let refusal = error as? CardFormatRefusal {
            return formatRefusal(refusal)
        }
        if let erase = error as? DiskEraseError {
            switch erase {
            case .refusedInternalDrive:
                return String(localized: "This is an internal drive, so it can't be formatted.")
            case .commandFailed:
                return String(localized: "The card couldn't be formatted.")
            case .toolMissing:
                return String(localized: "The disk tool is missing, so the card can't be formatted.")
            }
        }
        if let queue = error as? QueueStoreError {
            switch queue {
            case .corrupted:
                return String(localized: "The saved queue couldn't be read, so it was started fresh.")
            case .unsupportedVersion:
                return String(localized: "The saved queue was made by a newer version of Temperline.")
            }
        }
        return generic
    }

    static func formatRefusal(_ refusal: CardFormatRefusal) -> String {
        switch refusal {
        case .cardChanged:
            String(localized: "This isn't the same card that was imported.")
        case .internalDrive:
            String(localized: "This is an internal drive, so it can't be formatted.")
        case .driveHoldsOutput:
            String(localized: "The output folder is on this drive. Choose another drive for the output first.")
        case .missingOriginal(let name):
            String(localized: "\(name) has no verified copy on another drive.")
        case .changedOriginal(let name):
            String(localized: "The copy of \(name) no longer matches the original.")
        case .copyOnSameDrive(let name):
            String(localized: "The copy of \(name) must be on another drive.")
        case .uncopiedPhotos(let count):
            String(localized: "The card also has \(count) photos. Copy them first.")
        case .uncopiedOtherFiles(let count):
            String(localized: "The card has \(count) other files. Copy them first.")
        case .newFiles(let count):
            String(localized: "There are \(count) new files on the card since the import.")
        case .previousFailures(let count):
            String(localized: "\(count) recordings failed to copy.")
        case .skippedFiles(let count):
            String(localized: "\(count) files were skipped.")
        case .diskUnavailable:
            String(localized: "The card's disk couldn't be identified.")
        }
    }
}
