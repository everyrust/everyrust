import EveryrustUI
import UIKit

/// The iOS part of the crate `everyrust_device`: `EveryrustApp(plugins: [DevicePlugin()])`.
public struct DevicePlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.call("everyrust_device.read") { (_: ReadDevice) in
            let app = Bundle.main.infoDictionary
            return Device(
                app_version: app?["CFBundleShortVersionString"] as? String,
                app_build: app?["CFBundleVersion"] as? String,
                system_version: UIDevice.current.systemVersion,
                model: model,
                languages: Locale.preferredLanguages)
        }
        registry.call("everyrust_device.haptic") { (haptic: Haptic) in play(haptic) }
    }

    private func play(_ haptic: Haptic) {
        switch haptic {
        case .Success: UINotificationFeedbackGenerator().notificationOccurred(.success)
        case .Error: UINotificationFeedbackGenerator().notificationOccurred(.error)
        case .Selection: UISelectionFeedbackGenerator().selectionChanged()
        case .Tap: UIImpactFeedbackGenerator().impactOccurred()
        }
    }

    /// Such as `iPhone17,1`. `UIDevice` says only "iPhone".
    private var model: String {
        if let simulated = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] {
            return simulated
        }
        var system = utsname()
        uname(&system)
        return withUnsafeBytes(of: system.machine) { name in
            String(decoding: name.prefix { $0 != 0 }, as: UTF8.self)
        }
    }
}

// The same names as in Rust.

private struct ReadDevice: Decodable {}

private struct Device: Encodable {
    var platform = "Ios"
    let app_version: String?
    let app_build: String?
    let system_version: String
    let model: String
    let languages: [String]
}

private enum Haptic: String, Decodable { case Success, Error, Selection, Tap }
