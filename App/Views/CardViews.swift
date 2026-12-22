// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import SwiftUI

struct CardBannerView: View {
    @Environment(AppModel.self) private var model
    let banner: CardBannerState

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: icon)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.callout)
                if let subtitle {
                    Text(subtitle).font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer()
            if banner.canChange {
                Button("Change") { model.reopenCardSheet() }
            }
            if banner.canStop {
                Button("Stop") { model.stopCardWork() }
            }
            if case .failed = banner, model.cardCopySuspended {
                Button("Try Again") { model.resumeCardCopy() }
            }
            if banner.canEject {
                Button("Eject") { model.ejectCard() }
            }
            if case .outputMissing = banner {
                Button("Choose Folder…") {
                    if model.presentDestinationChooser() {
                        model.resumePausedOutput()
                    }
                }
            }
        }
        .padding(10)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8))
    }

    private var icon: String {
        switch banner {
        case .copying: "arrow.down.doc"
        case .copied: "checkmark.circle"
        case .converting: "film"
        case .cardMissing: "sdcard"
        case .outputMissing: "externaldrive.badge.exclamationmark"
        case .formatted: "checkmark.circle"
        case .failed: "exclamationmark.triangle"
        }
    }

    private var title: String {
        switch banner {
        case .copying(let copied, let total, let target):
            String(
                format: String(localized: "Copying %lld of %lld recordings to %@"),
                Int64(copied), Int64(total), target)
        case .copied: String(localized: "Everything is copied. You can remove the card.")
        case .converting(let name):
            String(
                format: String(localized: "Reading from %@. Keep the card inserted until everything is done."),
                name)
        case .cardMissing: String(localized: "Insert the card to continue.")
        case .outputMissing: String(localized: "The output folder is unavailable.")
        case .formatted: String(localized: "Card formatted. You can remove it.")
        case .failed(let message): message
        }
    }

    private var subtitle: String? {
        if case .cardMissing(let name) = banner { return name }
        return nil
    }
}

struct CardFormatOfferCard: View {
    @Environment(AppModel.self) private var model
    let offer: CardFormatOffer

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Image(systemName: "checkmark.seal")
                    .accessibilityHidden(true)
                Text(
                    String(
                        format: String(localized: "All %lld recordings are safe on this Mac."),
                        Int64(offer.recordingsSafe))
                )
                .font(.headline)
                Spacer()
            }
            if offer.canFormat {
                Text("Format the card so it's ready to use again?")
                if CardFormatAvailability.allowsFormatting {
                    HStack {
                        Button("Keep Card As It Is") { model.keepCardAsItIs() }
                        Button("Format Card…", role: .destructive) {
                            model.presentCardFormatConfirmation()
                        }
                    }
                } else {
                    HStack {
                        Button("Keep Card As It Is") { model.keepCardAsItIs() }
                        Button("Eject") { model.ejectCard() }
                    }
                    Text("Eject, then format in the camera")
                        .font(.caption)
                    Text("On the DCR-PJ5: HOME → Others → Format.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Text(
                    "The camera's own format is safest. Eject the card and format it in the camcorder's menu."
                )
                .font(.caption)
                .foregroundStyle(.secondary)
            } else {
                ForEach(offer.blockers, id: \.self) { blocker in
                    Text(blocker).font(.caption).foregroundStyle(.secondary)
                }
                if offer.pendingPhotos > 0 {
                    HStack {
                        Text(
                            offer.pendingPhotos == 1
                                ? String(localized: "The card also has 1 photo.")
                                : String(localized: "The card also has \(offer.pendingPhotos) photos.")
                        )
                        Button("Copy Photos") { model.copyCardPhotos() }
                    }
                    .font(.caption)
                }
                if offer.pendingOtherFiles > 0 {
                    HStack {
                        Text(
                            offer.pendingOtherFiles == 1
                                ? String(localized: "The card has 1 other file.")
                                : String(localized: "The card has \(offer.pendingOtherFiles) other files."))
                        Button("Copy Files") { model.copyCardPhotos() }
                    }
                    .font(.caption)
                }
                if offer.canEject {
                    Button("Eject") { model.ejectCard() }
                }
                Button("Keep Card As It Is") { model.keepCardAsItIs() }
            }
        }
        .padding(12)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8))
    }
}

struct FormatCardSheet: View {
    @Environment(AppModel.self) private var model
    let confirmation: CardFormatConfirmation

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(
                String(
                    format: String(localized: "Format %@ (%@)?"),
                    confirmation.card.identity.name,
                    Formatters.bytes(confirmation.cardCapacity ?? 0))
            )
            .font(.title2)
            Text(eraseMessage)
            Text(
                "If you can, keep another backup: this Mac would then hold the only copy of the originals."
            )
            .foregroundStyle(.secondary)
            Text(
                "The camera's own format is safest. Eject the card and format it in the camcorder's menu."
            )
            .font(.callout)
            .foregroundStyle(.secondary)
            HStack {
                Spacer()
                Button("Cancel") {
                    model.formatConfirmation = nil
                }
                .keyboardShortcut(.defaultAction)
                Button("Format", role: .destructive) {
                    model.performCardFormat()
                }
            }
        }
        .padding(24)
        .frame(width: 480, alignment: .leading)
        .onExitCommand {
            model.formatConfirmation = nil
        }
    }

    private var eraseMessage: String {
        let recordings = confirmation.inventory.recordings.count
        let photos = confirmation.inventory.photos.count
        let others = confirmation.inventory.otherFiles.count
        if photos == 0 && others == 0 {
            return String(
                format: String(localized: "This erases %lld recordings from the card. This can't be undone."),
                Int64(recordings))
        }
        return String(
            format: String(localized: "This erases %lld recordings, %lld photos and %lld other files from the card. This can't be undone."),
            Int64(recordings), Int64(photos), Int64(others))
    }
}
