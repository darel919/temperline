// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMedia

@main
enum TemperlineMain {
    static func main() {
        AnalysisHelper.serveIfRequested()
        TemperlineApp.main()
    }
}

struct TemperlineApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @State private var model = AppModel()

    var body: some Scene {
        Window("Temperline", id: "main") {
            ContentView(appDelegate: appDelegate)
                .environment(model)
        }
        .defaultSize(width: 1080, height: 700)
        .windowResizability(.contentMinSize)
        .commands {
            TemperlineCommands(model: model)
        }

        Settings {
            SettingsView()
                .environment(model)
        }
    }
}
