# Everyrust UI

Write your app's UI in Rust, and have it drawn by the platform's own components.

```text
view() → tree of nodes → diff → patches (JSON) → SwiftUI or Compose
                                        events ←
update() → effects (JSON) → URLSession or OkHttp, and files
                  results ←
```

- **Widgets:** `Text`, `Button`, `TextField`, `Icon`, `Row`, `Column`, `List`,
  `Tabs`, `Navigation`, `Screen`.
- **Meaning, not looks:** a button is `primary()`, not blue. The renderer picks
  the platform's style: Liquid Glass on iOS 26 and later, Material 3 on Android.
  A `primary()` button in a toolbar is a floating action button on Android.
- **Keys:** give items that move or disappear a key that is unique in their
  parent. The native control then follows the item.

The renderers are in [`swift/EveryrustUI`](../swift/EveryrustUI) and
[`android/everyrust-ui`](../android/everyrust-ui).
[`examples/notes-native`](../examples/notes-native) is an app that uses both.

## HTTP and storage

Start a request in `update`, and get the result as an event:

```rust,ignore
everyrust_ui::export_app!(Notes, Event::Started);

fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
    match event {
        // Sent once, before the first screen.
        Event::Started => Storage::get("notes").then_send(Event::Loaded),
        Event::RefreshPressed => Http::get("https://example.com/notes")
            .expect_json::<Vec<Note>>()
            .build()
            .then_send(Event::Received),
        // ...
    }
}
```

- **HTTP:** a 4xx or 5xx status is an `Err`. There are no cookies and no cache. A
  request stops after 60 seconds without data. Only `https` works, unless the app
  allows more in its `Info.plist` or its network security configuration.
- **Storage:** bytes under a key, in files that are private to the app. Operations
  run in the order in which you ask for them, and a crash never leaves half a value.
  The files are not encrypted by Everyrust and can be part of the device's backup, so
  **don't keep passwords or tokens in them**.

## Limits

- There is no renderer for the web. The SwiftUI one has been tried only on iOS.
- `export_app!` supports apps that use `UiEffect`: UI updates, HTTP and storage. For
  other effects, use `UiRuntime` from your own Rust code.
- A request can't be cancelled on the native side, and a body has to fit in memory.
  Storage is for small values: there are no queries, and each value is written whole.
- There is no secure storage, such as the Keychain.
- There are no images from files or URLs, custom drawing, sheets, alerts or
  animations that you control.
- `view` builds the whole tree after each event.

## Changing the protocol

`tests/contract.rs` holds the JSON from Rust to the fixtures that the Swift and
Kotlin tests read. After a change on purpose, run it with `UPDATE_FIXTURES=1`, and
update the renderers until these pass:

```sh
swift test --package-path swift/EveryrustUI
cd examples/notes-native/android && ./gradlew :everyrust-ui:testDebugUnitTest
```
