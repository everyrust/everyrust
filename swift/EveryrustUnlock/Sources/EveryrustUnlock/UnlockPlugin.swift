import EveryrustUI
import LocalAuthentication

/// The iOS part of the crate `everyrust_unlock`: `EveryrustApp(plugins: [UnlockPlugin()])`.
///
/// Face ID needs `NSFaceIDUsageDescription` in `Info.plist`.
public struct UnlockPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.call("everyrust_unlock.read") { (_: ReadLock) in try readLock() }
        registry.call("everyrust_unlock.unlock") { (call: Unlock) in try await unlock(call.reason) }
    }
}

@MainActor
private func readLock() throws -> String {
    let context = LAContext()
    guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) else {
        throw PluginUnavailable()
    }
    // Without a face or a finger that iOS knows, it asks for the passcode.
    guard context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) else {
        return "ScreenLock"
    }
    return switch context.biometryType {
    case .faceID: "FaceId"
    case .touchID: "TouchId"
    default: "ScreenLock"
    }
}

/// The answer is `false` if the user closes the screen or is not recognised.
@MainActor
private func unlock(_ reason: String) async throws -> Bool {
    do {
        return try await LAContext().evaluatePolicy(
            .deviceOwnerAuthentication, localizedReason: reason)
    } catch let error as LAError {
        switch error.code {
        case .userCancel, .systemCancel, .appCancel, .authenticationFailed: return false
        case .passcodeNotSet: throw PluginUnavailable()
        default: throw error
        }
    }
}

// The same names as in Rust.

private struct ReadLock: Decodable {}

private struct Unlock: Decodable { let reason: String }
