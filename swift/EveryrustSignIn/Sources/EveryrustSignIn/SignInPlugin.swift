#if canImport(UIKit)
    import AuthenticationServices
    import EveryrustUI
    import SwiftUI

    /// The iOS part of the crate `everyrust_sign_in`, for Apple and passkeys:
    /// `EveryrustApp(plugins: [SignInPlugin()])`. Google is in the package `EveryrustGoogleSignIn`.
    public struct SignInPlugin: Plugin {
        public init() {}

        public func register(in registry: PluginRegistry) {
            registry.view("everyrust_sign_in.apple") {
                (button: AppleButton, send: @escaping @MainActor (Outcome) -> Void) in
                AppleButtonView(button: button, send: send)
            }
            registry.call("everyrust_sign_in.create_passkey") { (call: PasskeyCall) in
                try await createPasskey(call.read())
            }
            registry.call("everyrust_sign_in.use_passkey") { (call: PasskeyCall) in
                try await usePasskey(call.read())
            }
        }
    }

    private struct AppleButtonView: View {
        let button: AppleButton
        let send: @MainActor (Outcome) -> Void
        @Environment(\.colorScheme) private var colorScheme

        var body: some View {
            SignInWithAppleButton(button.type) { request in
                request.requestedScopes = [.fullName, .email]
                request.nonce = button.nonce
            } onCompletion: { result in
                if let outcome = Outcome(result) { send(outcome) }
            }
            .signInWithAppleButtonStyle(colorScheme == .dark ? .white : .black)
            // The button can't change, so a new one takes its place.
            .id("\(button.label) \(button.nonce) \(colorScheme)")
            // Without a size, it takes all the room. Apple says how wide it can be.
            .frame(height: 44)
            .frame(maxWidth: 375)
        }
    }

    extension Outcome {
        /// It is `nil` if the user closed the screen.
        fileprivate init?(_ result: Result<ASAuthorization, any Error>) {
            switch result {
            case .success(let done):
                let credential = done.credential as? ASAuthorizationAppleIDCredential
                guard let credential, let token = credential.identityToken,
                    let code = credential.authorizationCode
                else {
                    self.init(error: "Apple gave no token")
                    return
                }
                let name = credential.fullName.map { $0.formatted() } ?? ""
                self.init(
                    account: AppleAccount(
                        id_token: String(decoding: token, as: UTF8.self),
                        code: String(decoding: code, as: UTF8.self),
                        name: name.isEmpty ? nil : name,
                        email: credential.email))
            case .failure(ASAuthorizationError.canceled): return nil
            case .failure(let error): self.init(error: error.localizedDescription)
            }
        }
    }

    @MainActor
    private func createPasskey(_ options: CreationOptions) async throws -> String? {
        guard let website = options.rp.id else { throw NoWebsite() }
        let request = ASAuthorizationPlatformPublicKeyCredentialProvider(
            relyingPartyIdentifier: website
        ).createCredentialRegistrationRequest(
            challenge: options.challenge.data, name: options.user.name, userID: options.user.id.data)
        request.displayName = options.user.displayName
        request.excludedCredentials = options.excludeCredentials?.map(\.descriptor)
        if let verification = options.authenticatorSelection?.userVerification {
            request.userVerificationPreference = .init(rawValue: verification)
        }
        if let attestation = options.attestation {
            request.attestationPreference = .init(rawValue: attestation)
        }
        guard let done = try await PasskeyScreen().show(request) else { return nil }
        guard let key = done.credential as? ASAuthorizationPlatformPublicKeyCredentialRegistration,
            let attestation = key.rawAttestationObject
        else { throw NoPasskey() }
        return try PasskeyAnswer(
            id: key.credentialID, isOnThisDevice: key.attachment == .platform,
            response: Registration(
                clientDataJSON: Base64URL(key.rawClientDataJSON),
                attestationObject: Base64URL(attestation))
        ).json()
    }

    @MainActor
    private func usePasskey(_ options: RequestOptions) async throws -> String? {
        guard let website = options.rpId else { throw NoWebsite() }
        let request = ASAuthorizationPlatformPublicKeyCredentialProvider(
            relyingPartyIdentifier: website
        ).createCredentialAssertionRequest(challenge: options.challenge.data)
        request.allowedCredentials = options.allowCredentials?.map(\.descriptor) ?? []
        if let verification = options.userVerification {
            request.userVerificationPreference = .init(rawValue: verification)
        }
        guard let done = try await PasskeyScreen().show(request) else { return nil }
        guard let key = done.credential as? ASAuthorizationPlatformPublicKeyCredentialAssertion
        else { throw NoPasskey() }
        return try PasskeyAnswer(
            id: key.credentialID, isOnThisDevice: key.attachment == .platform,
            response: Assertion(
                clientDataJSON: Base64URL(key.rawClientDataJSON),
                authenticatorData: Base64URL(key.rawAuthenticatorData),
                signature: Base64URL(key.signature),
                userHandle: Base64URL(key.userID))
        ).json()
    }

    extension KnownKey {
        fileprivate var descriptor: ASAuthorizationPlatformPublicKeyCredentialDescriptor {
            .init(credentialID: id.data)
        }
    }

    /// Shows the screen of iOS, and waits until the user is done with it.
    @MainActor
    private final class PasskeyScreen: NSObject, ASAuthorizationControllerDelegate,
        ASAuthorizationControllerPresentationContextProviding
    {
        private var waiting: CheckedContinuation<ASAuthorization?, any Error>?
        private var window: UIWindow?

        /// The answer is `nil` if the user closes it.
        func show(_ request: ASAuthorizationRequest) async throws -> ASAuthorization? {
            guard let window = PluginRegistry.screen?.viewIfLoaded?.window else {
                throw PluginUnavailable()
            }
            self.window = window
            let controller = ASAuthorizationController(authorizationRequests: [request])
            controller.delegate = self
            controller.presentationContextProvider = self
            // The controller keeps neither of the two alive.
            defer { withExtendedLifetime((self, controller)) {} }
            return try await withCheckedThrowingContinuation {
                waiting = $0
                controller.performRequests()
            }
        }

        private func finish(_ result: Result<ASAuthorization?, any Error>) {
            waiting?.resume(with: result)
            waiting = nil
        }

        func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
            window ?? ASPresentationAnchor()
        }

        func authorizationController(
            controller: ASAuthorizationController,
            didCompleteWithAuthorization authorization: ASAuthorization
        ) {
            finish(.success(authorization))
        }

        func authorizationController(
            controller: ASAuthorizationController, didCompleteWithError error: any Error
        ) {
            if case ASAuthorizationError.canceled = error {
                finish(.success(nil))
            } else {
                finish(.failure(error))
            }
        }
    }

    private struct NoPasskey: LocalizedError {
        var errorDescription: String? { "iOS gave no passkey" }
    }

    // The same names as in Rust.

    private struct AppleButton: Decodable {
        let label: String
        let nonce: String

        var type: SignInWithAppleButton.Label {
            switch label {
            case "sign_up": .signUp
            case "continue": .continue
            default: .signIn
            }
        }
    }

    private struct Outcome: Encodable {
        var account: AppleAccount?
        var error: String?
    }

    private struct AppleAccount: Encodable {
        let id_token: String
        let code: String
        let name: String?
        let email: String?
    }

    private struct PasskeyCall: Decodable {
        let options: String

        func read<Options: Decodable>() throws -> Options {
            try JSONDecoder().decode(Options.self, from: Data(options.utf8))
        }
    }
#endif
