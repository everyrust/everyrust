import EveryrustGoogleSignIn
import EveryrustHost
import EveryrustSignIn
import EveryrustUI
import SwiftUI

@main
struct AppMain: App {
    private let plugins: [any Plugin] = [SignInPlugin(), GoogleSignInPlugin()]

    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: plugins)
        }
    }
}
