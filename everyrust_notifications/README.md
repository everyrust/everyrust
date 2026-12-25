# Everyrust Notifications

A plugin for reminders that the app plans itself. The platform shows them, also when the app is
closed. It does not have push notifications, which come from a server.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `Reminder` | User Notifications | `AlarmManager` and a notification | `Unavailable` |

A browser has no way to plan a notification for later.

```rust,ignore
use everyrust_notifications::{CancelReminder, Reminder};

// In `update`:
Reminder::new("order-7", day, time, "Your tea comes today")
    .text("2 × Butter tea")
    .link("teashop://orders")
    .request()
    .then_send(Event::Planned)

CancelReminder::new("order-7").request().then_send(Event::Cancelled)
```

- **The day and time** are those of the place where the user is then. If the time is over, the
  answer is an error.
- **The id** is your own. A new reminder with the same id takes the place of the old one.
- **The link** is what a tap opens. The app gets it as the [`link` event](../docs/links.md) of
  `export_app!`, also if the tap starts the app.
- **Others can see the text** on the locked screen, so don't write a secret in it.

## The permission

The user has to allow notifications. `Reminder` asks for it if nobody has asked yet, but it is
better to ask when the user turns on something that needs it:

```rust,ignore
Event::ReminderChanged(true) => {
    return AllowNotifications {}.request().then_send(Event::ReminderAllowed);
}
Event::ReminderAllowed(Err(PluginError::Denied)) => // Turn it off, and offer the settings.
```

The platform shows the question only once or twice. After that, only the user can change it, in
the settings, which `OpenSettings` of [`everyrust_share`](../everyrust_share) opens.

## What to know

- **Android can be late.** It is often some minutes, and can be an hour while the phone is not
  used. An exact time needs a permission that Google Play allows only for clocks and calendars.
- **Android loses the reminders if the user stops the app** in the settings. Before Android 15,
  they come back only when the app plans them again.
- **iOS keeps the 64 next ones** of an app. So plan only the near ones if you have many.
- There is no reminder yet that repeats, and none with buttons or a picture.

On Android, the notification has a bell. For your own icon, add a drawable with the name
`everyrust_notification` to your app, in one colour on a clear background. The user sees the name
"Reminders" in the settings of the app. To translate it, add a string with the name
`everyrust_reminders`.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_notifications` |
| `apple/project.yml` | `EveryrustNotifications`, in `swift/EveryrustNotifications` |
| `AppMain.swift` | `import EveryrustNotifications`, `NotificationsPlugin()` |
| Gradle | `:everyrust-notifications`, in `android/everyrust-notifications` |
| `MainActivity.kt` | `import com.everyrust.notifications.NotificationsPlugin`, `NotificationsPlugin()` |

**On iOS, make the list of plugins in a property of the app,** and not in its `body`. If a tap
starts the app, iOS says so before there is a window, and the link would be lost:

```swift
import EveryrustUI

@main
struct AppMain: App {
    private let plugins: [any Plugin] = [NotificationsPlugin()]

    var body: some Scene {
        WindowGroup { EveryrustApp(plugins: plugins) }
    }
}
```

[`examples/tea-shop`](../examples/tea-shop) uses it to remind of a delivery.
