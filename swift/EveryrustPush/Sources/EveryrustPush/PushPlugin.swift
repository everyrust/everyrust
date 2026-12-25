import EveryrustNotifications
import EveryrustUI
import UIKit

/// The iOS part of the crate `everyrust_push`: `EveryrustApp(plugins: [PushPlugin()])`. The `App`
/// needs a `PushDelegate` too.
///
/// It has all of `NotificationsPlugin`. Make it in a property of your `App` as well, and not in
/// its `body`.
public struct PushPlugin: Plugin {
    private let notifications = NotificationsPlugin()

    public init() {}

    public func register(in registry: PluginRegistry) {
        notifications.register(in: registry)
        registry.call("everyrust_push.start") { (_: StartPush) in
            try await allowNotifications()
            let token = try await PushDelegate.register()
            return Address(
                token: token.map { String(format: "%02x", $0) }.joined(), sandbox: isSandbox)
        }
        registry.call("everyrust_push.stop") { (_: StopPush) in
            UIApplication.shared.unregisterForRemoteNotifications()
        }
    }

    /// The profile in the app says which service it is for. The App Store takes the profile out.
    private var isSandbox: Bool {
        #if targetEnvironment(simulator)
            return true
        #else
            guard
                let url = Bundle.main.url(
                    forResource: "embedded", withExtension: "mobileprovision"),
                let profile = try? Data(contentsOf: url),
                let key = profile.range(of: Data("<key>aps-environment</key>".utf8))
            else { return false }
            return profile[key.upperBound...].prefix(60).range(of: Data("development".utf8)) != nil
        #endif
    }
}

/// iOS gives the address of the device only to the delegate of the app. So the `App` needs this:
///
/// ```swift
/// @UIApplicationDelegateAdaptor private var push: PushDelegate
/// ```
///
/// If your app has a delegate of its own, make it a subclass, and call `super`.
open class PushDelegate: NSObject, UIApplicationDelegate {
    private static var isThere = false
    private static var waiting: [CheckedContinuation<Data, any Error>] = []

    public override init() {
        super.init()
        Self.isThere = true
    }

    static func register() async throws -> Data {
        guard isThere else { throw NoDelegate() }
        return try await withCheckedThrowingContinuation {
            waiting.append($0)
            UIApplication.shared.registerForRemoteNotifications()
        }
    }

    private static func finish(_ result: Result<Data, any Error>) {
        let done = waiting
        waiting = []
        for each in done { each.resume(with: result) }
    }

    open func application(
        _ application: UIApplication,
        didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data
    ) {
        Self.finish(.success(deviceToken))
    }

    open func application(
        _ application: UIApplication,
        didFailToRegisterForRemoteNotificationsWithError error: any Error
    ) {
        Self.finish(.failure(error))
    }
}

private struct NoDelegate: LocalizedError {
    var errorDescription: String? { "the App has no PushDelegate" }
}

// The same names as in Rust.

private struct StartPush: Decodable {}

private struct StopPush: Decodable {}

private struct Address: Encodable {
    var service = "apple"
    let token: String
    let sandbox: Bool
}
