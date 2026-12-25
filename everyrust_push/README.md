# Everyrust Push

A plugin for push notifications: those that your server sends, also when the app is closed. For
reminders that the app plans itself, [`everyrust_notifications`](../everyrust_notifications) is
enough, and needs no server.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `StartPush` | Apple Push Notification service | Firebase Cloud Messaging | `Unavailable` |

```rust,ignore
use everyrust_push::{PushAddress, StartPush, StopPush};

// In `update`:
StartPush {}.request().then_send(Event::PushStarted)
StopPush {}.request().then_send(Event::PushStopped)

Event::PushStarted(Ok(address)) => // Give the address to your server.
Event::PushStarted(Err(PluginError::Denied)) => // Turn it off, and offer the settings.
```

- **`StartPush`** asks the user for the permission, if nobody has asked yet. So do it first when the
  user turns on something that needs it.
- **Do it again at each start of the app** after that, because the address can change. Give a new
  one to your server.
- **`PushAddress`** says which service your server has to use. As JSON it is
  `{"service":"apple","token":"…","sandbox":false}` or `{"service":"firebase","id":"…"}`.
- **`StopPush`** is for when the user turns it off or signs out. Tell your server too.
- **Everybody can see the text** on the locked screen, so don't write a secret in it.

[`examples/push`](../examples/push) is a small app that shows the address.

## Set up Apple

This needs a paid account of the Apple Developer Program.

1. In [Certificates, Identifiers & Profiles](https://developer.apple.com/account/resources), under
   Keys, make a key with "Apple Push Notifications service". Download the `.p8` file. Apple gives it
   only once. Note the id of the key, and the id of your team.
2. In `apple/project.yml`, add the entitlement to the target, and your team to its settings:

   ```yaml
   entitlements:
     path: App/App.entitlements
     properties:
       aps-environment: development
   settings:
     DEVELOPMENT_TEAM: YOUR_TEAM_ID
   ```

   Xcode turns on push notifications for the app id when it signs the app, and uses the production
   service for the App Store.

The `.p8` file can send to all your apps. Keep it on the server only, and never in the app or in git.

## Set up Firebase

1. In the [Firebase console](https://console.firebase.google.com), make a project, and add an Android
   app with your `applicationId`.
2. Download `google-services.json` to `android/app`.
3. Add the plugin that reads it. In `android/build.gradle.kts`:

   ```kotlin
   id("com.google.gms.google-services") version "4.6.0" apply false
   ```

   and in the `plugins` of `android/app/build.gradle.kts`:

   ```kotlin
   id("com.google.gms.google-services")
   ```

4. For your server, make a key of a service account in the project settings, under Service accounts.
   Keep it on the server only.

The app needs a device with Google Play services. Take the file from the console as it is: if the API
key in it has a wrong form, Firebase gives no answer at all. Firebase hears of a device only after `StartPush`.

## Send a notification

### To Apple

`POST` over HTTP/2 to `https://api.push.apple.com/3/device/TOKEN`, or to
`https://api.sandbox.push.apple.com/3/device/TOKEN` if `sandbox` is true:

```text
authorization: bearer YOUR_SIGNED_TOKEN
apns-topic: YOUR_BUNDLE_ID
apns-push-type: alert
```

```json
{
  "aps": { "alert": { "title": "Your tea comes today", "body": "2 × Butter tea" }, "sound": "default" },
  "link": "teashop://orders"
}
```

Apple says [how to sign the token](https://developer.apple.com/documentation/usernotifications/establishing-a-token-based-connection-to-apns)
with the `.p8` key.

### To Firebase

`POST` to `https://fcm.googleapis.com/v1/projects/YOUR_PROJECT/messages:send`, with an access token
of the service account:

```json
{
  "message": {
    "fid": "ID",
    "data": {
      "id": "order-7",
      "title": "Your tea comes today",
      "text": "2 × Butter tea",
      "link": "teashop://orders"
    },
    "android": { "priority": "high" }
  }
}
```

Use `data` and not `notification`. If the app is closed, Firebase shows a `notification` itself, and
then a tap does not open the link. Only `title` is needed. A new notification with the same `id` takes
the place of the old one.

In both, **the link** is what a tap opens. The app gets it as the [`link` event](../docs/links.md) of
`export_app!`, also if the tap starts the app.

If the service answers that the address is not registered any more, forget it.

## Try it without an account

The iOS simulator shows a notification from a file. Write the JSON for Apple in `push.json`:

```sh
xcrun simctl push booted YOUR_BUNDLE_ID push.json
```

This works after the user allowed notifications, also while the app still waits for its address. Not
every simulator gets one from Apple.

## What to know

- **Neither service promises to deliver.** Don't send what the user must not miss only in this way.
- **Android delivers nothing after "Force stop"** in the settings, until the user opens the app.
- **Google can make `high` messages slow** for an app that gets them and shows no notification.
- There are no pictures, buttons, badges or silent messages yet, and no Web Push.
- The notification on Android has the icon of
  [`everyrust_notifications`](../everyrust_notifications). The user sees the name "Messages" in the
  settings of the app. To translate it, add a string with the name `everyrust_messages`.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_push` |
| `apple/project.yml` | `EveryrustPush`, in `swift/EveryrustPush` |
| `AppMain.swift` | `import EveryrustPush`, `PushPlugin()` |
| Gradle | `:everyrust-push`, in `android/everyrust-push`, and `:everyrust-notifications`, in `android/everyrust-notifications` |
| `MainActivity.kt` | `import com.everyrust.push.PushPlugin`, `PushPlugin()` |

`PushPlugin()` has all of `NotificationsPlugin()`, so add only one of them.

**On iOS, the app needs a `PushDelegate` too,** and the list of plugins in a property. iOS gives the
address only to the delegate of the app, and tells of a tap that starts the app before there is a
window:

```swift
import EveryrustUI

@main
struct AppMain: App {
    @UIApplicationDelegateAdaptor private var push: PushDelegate
    private let plugins: [any Plugin] = [PushPlugin()]

    var body: some Scene {
        WindowGroup { EveryrustApp(plugins: plugins) }
    }
}
```
