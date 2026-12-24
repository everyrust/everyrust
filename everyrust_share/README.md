# Everyrust Share

A plugin that shares, copies, pastes, and opens links and the settings, with what each platform has for it.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `Share` | Share sheet | Sharesheet | Web Share, where the browser has it |
| `CopyText` | `UIPasteboard` | `ClipboardManager` | Clipboard API |
| `PasteButton` | SwiftUI's `PasteButton` | Material 3 `TextButton` | `<button>` with the Clipboard API |
| `OpenSettings` | The page of the app in Settings | The page of the app in Settings | Not there |
| `OpenLink` | The app for the link | The app for the link | A new tab, or the app for `mailto:` and `tel:` |

```rust,ignore
use everyrust_share::{CopyText, OpenLink, OpenSettings, PasteButton, Share};

// In `update`:
Share::text("A good tea").link("https://example.com").request().then_send(Event::Shared)
CopyText::new("4711").request().then_send(Event::Copied)
OpenLink::to("mailto:tea@example.com").request().then_send(Event::Opened)
OpenSettings {}.request().then_send(Event::Opened)

// In `view`:
PasteButton::node("Paste", Event::Pasted)
```

Each answer is a `Result<(), PluginError>`. `PluginError::Unavailable` means that the device or
the browser can't do it, or that the app has not added the plugin.

- **Share** does not say what the user chose. Firefox on a computer has no share sheet, so offer
  `CopyText` there.
- **Paste** is a button of the platform, because an app can't read the clipboard without the
  user. iOS and Android write its label themselves.
- **The settings** are for what the user did not allow before, such as the camera. A browser has
  no such page.
- **In a browser,** all but `OpenLink` need `https` or `localhost`. Links such as `javascript:`
  are refused.

## Add it to an app

The paths below are for a copy of this repository next to your app. Your app already has such
lines for `everyrust_ui`, so use the same start of the path.

1. **Rust,** in `Cargo.toml`:

   ```toml
   everyrust_share = { path = "../everyrust/everyrust_share" }
   ```

2. **iOS,** in `apple/project.yml`, and then run `xcodegen`:

   ```yaml
   packages:
     EveryrustShare:
       path: ../../everyrust/swift/EveryrustShare
   # In the `dependencies` of the target:
         - package: EveryrustShare
   ```

   and in `AppMain.swift`:

   ```swift
   import EveryrustShare

   EveryrustApp(plugins: [SharePlugin()])
   ```

3. **Android,** in `android/settings.gradle.kts`:

   ```kotlin
   include(":everyrust-share")
   project(":everyrust-share").projectDir = file("../../everyrust/android/everyrust-share")
   ```

   in `android/app/build.gradle.kts`:

   ```kotlin
   implementation(project(":everyrust-share"))
   ```

   and in `MainActivity.kt`:

   ```kotlin
   import com.everyrust.share.SharePlugin

   EveryrustApp(library = "my_app", plugins = listOf(SharePlugin()))
   ```

A browser needs only the first step. [`examples/tea-shop`](../examples/tea-shop) uses all of it.

To write a plugin of your own, see [Plugins](../docs/plugins.md).
