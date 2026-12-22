// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMedia

struct PreviewSurface: NSViewRepresentable {
    let holder: PreviewSurfaceHolder
    let divider: Double

    func makeNSView(context: Context) -> PreviewContainerView {
        let view = PreviewContainerView()
        holder.install(view.sinks)
        return view
    }

    func updateNSView(_ nsView: PreviewContainerView, context: Context) {
        nsView.setDivider(divider)
    }
}
