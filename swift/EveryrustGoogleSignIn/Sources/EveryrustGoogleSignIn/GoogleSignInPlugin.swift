import EveryrustUI
import GoogleSignIn
import GoogleSignInSwift
import OSLog
import SwiftUI

/// The iOS part of the crate `everyrust_sign_in`, for Google:
/// `EveryrustApp(plugins: [GoogleSignInPlugin()])`.
public struct GoogleSignInPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.view("everyrust_sign_in.google") {
            (button: GoogleButton, send: @escaping @MainActor (Outcome) -> Void) in
            GoogleButtonView(button: button, send: send)
        }
        registry.call("everyrust_sign_in.sign_out_of_google") { (_: SignOutOfGoogle) in
            GIDSignIn.sharedInstance.signOut()
        }
    }
}

private struct GoogleButtonView: View {
    let button: GoogleButton
    let send: @MainActor (Outcome) -> Void
    @Environment(\.colorScheme) private var colorScheme
    @State private var isOpen = false

    var body: some View {
        GoogleSignInButton(
            scheme: colorScheme == .dark ? .dark : .light, style: .wide,
            state: isOpen ? .disabled : .normal
        ) {
            isOpen = true
            Task {
                if let outcome = await button.signIn() { send(outcome) }
                isOpen = false
            }
        }
        .disabled(isOpen)
        .frame(maxWidth: 375)
    }
}

extension GoogleButton {
    /// The answer is `nil` if the user closes the screen.
    @MainActor
    fileprivate func signIn() async -> Outcome? {
        guard let ios_client_id, let screen = PluginRegistry.screen, isSetUp(ios_client_id) else {
            return Outcome()
        }
        let google = GIDSignIn.sharedInstance
        google.configuration = GIDConfiguration(
            clientID: ios_client_id, serverClientID: client_id)
        do {
            let done = try await google.signIn(
                withPresenting: screen, hint: nil, additionalScopes: nil, nonce: nonce)
            guard let token = done.user.idToken?.tokenString else {
                return Outcome(error: "Google gave no token")
            }
            return Outcome(account: GoogleAccount(id_token: token))
        } catch GIDSignInError.canceled {
            return nil
        } catch {
            return Outcome(error: error.localizedDescription)
        }
    }

    /// Google's library ends the app if `Info.plist` does not have the scheme.
    private func isSetUp(_ id: String) -> Bool {
        let scheme = id.split(separator: ".").reversed().joined(separator: ".")
        let types = Bundle.main.object(forInfoDictionaryKey: "CFBundleURLTypes")
        let schemes = (types as? [[String: Any]] ?? [])
            .flatMap { $0["CFBundleURLSchemes"] as? [String] ?? [] }
        if schemes.contains(where: { $0.lowercased() == scheme.lowercased() }) { return true }
        Logger(subsystem: "everyrust", category: "sign-in").error(
            "Google sign-in needs the scheme \(scheme) in CFBundleURLTypes of Info.plist")
        return false
    }
}

// The same names as in Rust.

private struct GoogleButton: Decodable {
    let client_id: String
    let ios_client_id: String?
    let nonce: String
}

private struct SignOutOfGoogle: Decodable {}

private struct Outcome: Encodable {
    var account: GoogleAccount?
    var error: String?
}

private struct GoogleAccount: Encodable { let id_token: String }
