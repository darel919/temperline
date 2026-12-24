// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct ContentView: View {
    @Environment(AppModel.self) private var model
    let appDelegate: AppDelegate?

    var body: some View {
        @Bindable var model = model
        Group {
            if model.entries.isEmpty {
                EmptyStateView()
            } else {
                browser
            }
        }
        .frame(minWidth: 860, minHeight: 560)
        .toolbar { toolbar }
        .safeAreaInset(edge: .top, spacing: 0) { topBanners }
        .alert(
            model.alert?.title ?? "",
            isPresented: Binding(
                get: { model.alert != nil },
                set: { shown in if !shown { model.alert = nil } }),
            presenting: model.alert
        ) { _ in
            Button("OK", role: .cancel) {}
        } message: { alert in
            Text(alert.message)
        }
        .sheet(isPresented: $model.cardSheetShown) {
            CardImportSheet()
        }
        .sheet(item: $model.formatConfirmation) { confirmation in
            FormatCardSheet(confirmation: confirmation)
        }
        .sheet(isPresented: .constant(model.updates.isInstalling)) {
            UpdateProgressSheet()
        }
        .dropDestination(for: URL.self) { urls, _ in
            model.importURLs(urls)
            return true
        }
        .onAppear {
            appDelegate?.attach(model: model)
            model.startMonitor()
        }
        .task {
            await model.updates.checkAtLaunch(app: model)
        }
        .onDisappear {
            model.pausePlayback()
            model.stopMonitor()
        }
    }

    private var browser: some View {
        VStack(spacing: 0) {
            columns
            Divider()
            BottomBar()
        }
    }

    private var columns: some View {
        @Bindable var model = model
        return NavigationSplitView {
            QueueSidebar()
                .navigationSplitViewColumnWidth(min: 220, ideal: 260, max: 360)
        } detail: {
            VStack(spacing: 0) {
                PreviewPane()
                Divider()
                TransportBar()
            }
        }
        .navigationTitle("Temperline")
        .inspector(isPresented: $model.inspectorShown) {
            InspectorView()
                .inspectorColumnWidth(min: 270, ideal: 300, max: 380)
        }
    }

    @ViewBuilder private var topBanners: some View {
        if model.cardBanner != nil || model.cardFormatOffer != nil {
            VStack(spacing: 8) {
                if let banner = model.cardBanner {
                    CardBannerView(banner: banner)
                }
                if let offer = model.cardFormatOffer {
                    CardFormatOfferCard(offer: offer)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .automatic) {
            MonitorReadout()
        }
        ToolbarItem(placement: .primaryAction) {
            Menu {
                Button("Add Files…") { model.presentAddFiles() }
                Button("Import Folder…") { model.presentImportFolder() }
            } label: {
                Label("Add", systemImage: "plus")
            }
            .menuIndicator(.hidden)
            .help("Add clips")
            .accessibilityLabel("Add clips")
        }
        ToolbarItem(placement: .primaryAction) {
            Button {
                model.inspectorShown.toggle()
            } label: {
                Label("Inspector", systemImage: "sidebar.trailing")
            }
            .help("Show or hide the inspector")
            .accessibilityLabel("Show or hide the inspector")
        }
    }
}
