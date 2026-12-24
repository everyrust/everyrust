import EveryrustHost
import EveryrustShare
import SwiftUI

@main
struct AppMain: App {
    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: [SharePlugin()])
        }
    }
}
