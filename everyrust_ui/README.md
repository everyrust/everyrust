# Everyrust UI

Write your app's UI in Rust, and have it drawn by the platform's own components.

```text
view() → tree of nodes → diff → patches (JSON) → SwiftUI
                                        events ←
```

- **Widgets:** `Text`, `Button`, `TextField`, `Icon`, `Row`, `Column`, `List`,
  `Tabs`, `Navigation`, `Screen`.
- **Meaning, not looks:** a button is `primary()`, not blue. The renderer picks
  the platform's style, such as Liquid Glass on iOS 26 and later.
- **Keys:** give items that move or disappear a key that is unique in their
  parent. The native control then follows the item.

The renderer for Apple platforms is in [`swift/EveryrustUI`](../swift/EveryrustUI),
and [`examples/notes-native`](../examples/notes-native) is an app that uses it.

## Limits

- SwiftUI is the only renderer, and only iOS has been tried.
- `export_app!` supports apps that use `UiEffect`, which can only update the UI.
  For HTTP, storage and other effects, use `UiRuntime` from your own Rust code.
- There are no images from files or URLs, custom drawing, sheets, alerts or
  animations that you control.
- `view` builds the whole tree after each event.

## Changing the protocol

`tests/contract.rs` holds the JSON from Rust to the fixtures that the Swift tests
read. After a change on purpose, run it with `UPDATE_FIXTURES=1`, and update the
renderer until `swift test --package-path swift/EveryrustUI` passes.
