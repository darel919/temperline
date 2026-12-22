// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct EmptyStateView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(spacing: 18) {
            Image(systemName: "sdcard")
                .font(.system(size: 44, weight: .light))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            VStack(spacing: 6) {
                Text("Insert your Handycam card")
                    .font(.title2)
                Text("or drop files here")
                    .foregroundStyle(.secondary)
            }
            Button("Choose Files…") {
                model.presentAddFiles()
            }
            .buttonStyle(.borderedProminent)
            .accessibilityLabel("Choose video files")
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
