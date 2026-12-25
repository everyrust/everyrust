import EveryrustHost
import EveryrustPush
import EveryrustShare
import EveryrustUI
import SwiftUI

@main
struct AppMain: App {
    @UIApplicationDelegateAdaptor private var push: PushDelegate
    private let plugins: [any Plugin] = [SharePlugin(), PushPlugin()]

    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: plugins)
        }
    }
}
