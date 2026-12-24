#if canImport(UIKit)
    import UIKit

    extension PluginRegistry {
        /// What the user sees now, such as a sheet of the app. A plugin can show a view controller
        /// above it.
        public static var screen: UIViewController? {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
            var screen = scene?.keyWindow?.rootViewController
            while let next = screen?.presentedViewController, !next.isBeingDismissed {
                screen = next
            }
            return screen
        }
    }
#endif
