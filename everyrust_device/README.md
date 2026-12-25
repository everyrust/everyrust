# Everyrust Device

A plugin that says which version of the app runs where and which languages the user reads, and
that plays haptics. It needs no permission.

```rust,ignore
use everyrust_device::{Haptic, ReadDevice};

// In `update`:
ReadDevice {}.request().then_send(Event::DeviceRead)
render().and(Haptic::Success.play())
```

## The device

`ReadDevice` answers with a `Device`. What the platform does not say is `None`.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `app_version` | `CFBundleShortVersionString` | `versionName` | None |
| `app_build` | `CFBundleVersion` | `versionCode` | None |
| `system_version` | `18.5` | `16` | None |
| `model` | `iPhone17,1` | `Google Pixel 9` | None |
| `languages` | `Locale.preferredLanguages` | The languages of the app, then of the device | `navigator.languages` |

- **Languages** are in the order of the user, such as `["dz-BT", "en-US"]`. `language()` is the
  first one without the country. The user can change them while your app is in the background, so
  ask again [when it comes back](../everyrust_ui/README.md#the-app-in-the-background).
- **The version on iOS** is `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` in
  `apple/project.yml`. If your app is from before they were there, add them.
- **Privacy:** nothing here says who the user is. If you send it to a server, say so in the
  privacy form of the store.
- **Online or not** is not here, because Everyrust itself
  [tells the app](../everyrust_ui/README.md) about it.

## Haptics

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `Success` | Notification, success | `CONFIRM` | Vibrates once |
| `Error` | Notification, error | `REJECT` | Vibrates twice |
| `Selection` | Selection | `SEGMENT_TICK` | Vibrates very shortly |
| `Tap` | Impact | `CONTEXT_CLICK` | Vibrates shortly |

Play one together with something that the user sees, and only for what matters. The controls of
the platforms, such as a switch, already have their own.

Nothing happens where there are none, such as on an iPad, on a computer, and in Safari and Firefox,
or if the user has turned them off. So `play()` has no answer.

## Add it to an app

The paths below are for a copy of this repository next to your app. Your app already has such
lines for `everyrust_ui`, so use the same start of the path.

1. **Rust,** in `Cargo.toml`:

   ```toml
   everyrust_device = { path = "../everyrust/everyrust_device" }
   ```

2. **iOS,** in `apple/project.yml`, and then run `xcodegen`:

   ```yaml
   packages:
     EveryrustDevice:
       path: ../../everyrust/swift/EveryrustDevice
   # In the `dependencies` of the target:
         - package: EveryrustDevice
   ```

   and in `AppMain.swift`:

   ```swift
   import EveryrustDevice

   EveryrustApp(plugins: [DevicePlugin()])
   ```

3. **Android,** in `android/settings.gradle.kts`:

   ```kotlin
   include(":everyrust-device")
   project(":everyrust-device").projectDir = file("../../everyrust/android/everyrust-device")
   ```

   in `android/app/build.gradle.kts`:

   ```kotlin
   implementation(project(":everyrust-device"))
   ```

   and in `MainActivity.kt`:

   ```kotlin
   import com.everyrust.device.DevicePlugin

   EveryrustApp(library = "my_app", plugins = listOf(DevicePlugin()))
   ```

A browser needs only the first step. [`examples/tea-shop`](../examples/tea-shop) uses all of it.

To write a plugin of your own, see [Plugins](../docs/plugins.md).
