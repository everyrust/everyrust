import EveryrustUI
import OSLog
import UIKit
import UserNotifications

/// The iOS part of the crate `everyrust_notifications`:
/// `EveryrustApp(plugins: [NotificationsPlugin()])`.
///
/// Make it in a property of your `App`, and not in its `body`. If a tap on a notification starts
/// the app, iOS says so before there is a window.
public struct NotificationsPlugin: Plugin {
    public init() {
        // The center does not keep it alive.
        UNUserNotificationCenter.current().delegate = Taps.shared
    }

    public func register(in registry: PluginRegistry) {
        Taps.shared.connect { [weak registry] in registry?.open($0) }

        registry.call("everyrust_notifications.allow") { (_: AllowNotifications) in
            try await allowNotifications()
        }
        registry.call("everyrust_notifications.remind") { (reminder: Reminder) in
            let trigger = UNCalendarNotificationTrigger(
                dateMatching: reminder.moment, repeats: false)
            guard trigger.nextTriggerDate() != nil else { throw TimeIsOver() }
            try await allowNotifications()
            let content = UNMutableNotificationContent()
            content.title = reminder.title
            content.body = reminder.text
            content.sound = .default
            if let link = reminder.link { content.userInfo = [Taps.link: link] }
            try await UNUserNotificationCenter.current().add(
                UNNotificationRequest(identifier: reminder.id, content: content, trigger: trigger))
        }
        registry.call("everyrust_notifications.cancel") { (reminder: CancelReminder) in
            let center = UNUserNotificationCenter.current()
            center.removePendingNotificationRequests(withIdentifiers: [reminder.id])
            center.removeDeliveredNotifications(withIdentifiers: [reminder.id])
        }
    }
}

/// For the call of a plugin: asks the user if the app may show notifications. iOS shows the question
/// only the first time.
public func allowNotifications() async throws {
    let isAllowed = try await UNUserNotificationCenter.current()
        .requestAuthorization(options: [.alert, .sound])
    if !isAllowed { throw PluginDenied() }
}

/// Hears of the notifications that the user taps.
private final class Taps: NSObject, UNUserNotificationCenterDelegate {
    @MainActor static let shared = Taps()
    /// The name in the content of a notification, also of one from a server.
    static let link = "link"

    @MainActor private var open: ((URL) -> Void)?
    /// Of the tap that started the app.
    @MainActor private var first: URL?
    @MainActor private var sawLaunch = false

    @MainActor private override init() {
        super.init()
        NotificationCenter.default.addObserver(
            forName: UIApplication.didFinishLaunchingNotification, object: nil, queue: nil
        ) { _ in
            MainActor.assumeIsolated { Taps.shared.sawLaunch = true }
        }
    }

    @MainActor func connect(_ open: @escaping (URL) -> Void) {
        self.open = open
        if !sawLaunch {
            Logger(subsystem: "everyrust", category: "notifications").error(
                "Make NotificationsPlugin() in a property of your App, or some taps are lost")
        }
        // The app is ready after this.
        Task { if let first { tapped(first) } }
    }

    @MainActor private func tapped(_ link: URL) {
        first = open == nil ? link : nil
        open?(link)
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let link = response.notification.request.content.userInfo[Self.link] as? String
        if let link, let url = URL(string: link) {
            Task { @MainActor in Taps.shared.tapped(url) }
        }
        completionHandler()
    }

    /// Without this, iOS shows nothing while the app is open.
    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler:
            @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .list, .sound])
    }
}

private struct TimeIsOver: LocalizedError {
    var errorDescription: String? { "the time of the reminder is over" }
}

// The same names as in Rust.

private struct AllowNotifications: Decodable {}

private struct CancelReminder: Decodable { let id: String }

private struct Reminder: Decodable {
    let id: String
    /// Such as `2026-12-28`.
    let day: String
    /// Such as `09:00`.
    let time: String
    let title: String
    let text: String
    let link: String?

    /// It has no time zone, so it stays 09:00 if the user travels.
    var moment: DateComponents {
        let day = day.split(separator: "-").map { Int($0) }
        let time = time.split(separator: ":").map { Int($0) }
        return DateComponents(
            calendar: Calendar(identifier: .gregorian), year: day[0], month: day[1], day: day[2],
            hour: time[0], minute: time[1])
    }
}
