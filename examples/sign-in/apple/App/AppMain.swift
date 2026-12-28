import EveryrustGoogleSignIn
import EveryrustHost
import EveryrustSignIn
import EveryrustUI
import EveryrustWebView
import SwiftUI

@main
struct AppMain: App {
    private let plugins: [any Plugin] = [SignInPlugin(), GoogleSignInPlugin(), WebViewPlugin()]

    var body: some Scene {
        WindowGroup {
            EveryrustApp(plugins: plugins)
        }
    }
}
