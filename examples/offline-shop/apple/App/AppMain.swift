import EveryrustBackground
import EveryrustHost
import EveryrustUI
import SwiftUI

@main
struct AppMain: App {
    private let plugins: [any Plugin] = [BackgroundPlugin()]

    /// iOS can start the app only to send the bills, without a window.
    init() {
        EveryrustApp.start(plugins: plugins)
    }

    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: plugins)
        }
    }
}
