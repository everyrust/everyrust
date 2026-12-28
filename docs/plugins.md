# Plugins

A plugin adds native work or a native view to an app, without a change to Everyrust. It is a
library with a part in Rust, one in Swift and one in Kotlin.
[`everyrust_share`](../everyrust_share) is a complete one to copy from, and
[`everyrust_photos`](../everyrust_photos) one that opens a screen of the platform and gives files.

There are two things to add:

- **A call:** the app asks for something and gets one answer, such as the level of the battery.
- **A view:** a native view in the UI tree, which can send events, such as a map.

Both cross as JSON. The types in Swift and Kotlin have the same field names as in Rust.

## A call

In Rust, say what goes in and what comes out:

```rust,ignore
use everyrust_ui::plugin::{self, Call};

#[derive(Serialize, Deserialize)]
struct BatteryLevel {}

impl Call for BatteryLevel {
    const NAME: &'static str = "battery.level";
    type Output = u8;
}

// In `update` of an app:
plugin::request(BatteryLevel {}).then_send(Event::LevelRead)
```

In Swift and Kotlin, do the work under the same name:

```swift
public struct BatteryPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.call("battery.level") { (_: BatteryLevel) -> Int in
            UIDevice.current.isBatteryMonitoringEnabled = true
            let level = UIDevice.current.batteryLevel
            guard level >= 0 else { throw PluginUnavailable() }
            return Int(level * 100)
        }
    }
}

private struct BatteryLevel: Decodable {}
```

```kotlin
class BatteryPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("battery.level") { context, _: BatteryLevel ->
            val battery = context.getSystemService(BatteryManager::class.java)
            battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
        }
    }
}

@Serializable private class BatteryLevel
```

- **Threads:** both run on the main thread and can wait, with `async` and `suspend`. Do heavy
  work on another thread.
- **Errors:** throw `PluginUnavailable` if the device can't do it. Rust gets
  `PluginError::Unavailable`. Any other error is `PluginError::Failed` with its text.
- **Permissions:** ask the user when they press the button for it, and not before. Throw
  `PluginDenied` if they say no, now or before. Rust gets `PluginError::Denied`.
- **To show something above the app:** use `PluginRegistry.screen` in Swift, and the `context` in
  Kotlin, which is the activity.
- **To wait for another screen:** use `context.askActivity(contract, input)` in Kotlin, with one of
  the `ActivityResultContracts`, such as a picker or the question for a permission.
- **Something outside the app that the user tapped,** such as a notification: give the app a
  link, with `registry.open` in Swift, and with an `Intent` to its activity in Kotlin.
- **Time that the system gives the app,** such as for work in the background: `registry.background`
  with a name gives the app the `background` event of `export_app!`, and `registry.backgroundEnded`
  says that the time is over. Without a window, `PluginRegistry.start()` in Swift and
  `PluginRegistry.start(context)` in Kotlin start the Rust code first, if the app prepared it with
  `EveryrustApp.prepare(plugins:)` or `prepareEveryrust`.
  [`everyrust_background`](../everyrust_background) does it.
- **Something that comes later, many times,** such as a purchase that a parent agreed to: a call
  can wait until there is one, and keep what comes meanwhile for the next time. The app asks again
  after each answer. Answer an earlier call that still waits with nothing, so that only one waits.
  [`everyrust_purchases`](../everyrust_purchases) does it with `PurchaseUpdates`.
- **Files:** use `plugin::Bytes` in Rust, `Data` in Swift, and a `String` with `Base64` in Kotlin.
- **Nothing to answer:** use `type Output = ()`, and return nothing in Swift and Kotlin.

## A view

```rust,ignore
#[derive(Serialize, Deserialize)]
struct Dial {
    label: String,
}

impl NativeView for Dial {
    const NAME: &'static str = "dial.dial";
    type Event = i32;
}

// In `view` of an app:
plugin::node(&dial, Event::Turned)
```

```swift
registry.view("dial.dial") { (dial: Dial, send: @escaping @MainActor (Int) -> Void) in
    DialView(label: dial.label, turned: send)
}
```

```kotlin
registry.view("dial.dial") { dial: Dial, send: (Int) -> Unit, modifier ->
    DialView(dial.label, onTurned = send, modifier)
}
```

When the fields change, the platform draws the view again with the new ones. Give the `modifier`
to the outer composable, because it holds the place in the layout. Use the platform's own control
in the view ([native first](../CLAUDE.md)).

## In a browser

There is no other language there, so the part in Rust does it. For a call, write `run`. For a
view, write `create` and `update`, and send events with `plugin::send`. Put
`#[cfg(target_arch = "wasm32")]` on each. Without them, a call answers `PluginError::Unavailable`.

## Use it in an app

The app gives the Swift and Kotlin parts to `EveryrustApp` at the start. The
[steps for each platform](../everyrust_share/README.md#add-it-to-an-app) are the same for every
plugin. If a plugin is missing there, a call answers `PluginError::Unavailable`, a view shows a
text that says so, and the log names it.

## Limits

- Nothing checks that the types in the three languages match. A wrong one is an error when the
  app runs, so try each call and view once on each platform.
- A call has one answer. For many, such as a position that changes, use a view, or ask again.
- The app adds each plugin by hand, in the files of each platform.
- With [hot reload](../everyrust_cli/README.md#hot-reload), only the Rust part changes in the open
  app. Swift and Kotlin need a build.
