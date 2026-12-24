# Contributing to Everyrust

Thank you for helping. Everyrust is at an early stage, so the process is small:

1. For anything larger than a small fix, open an issue first and describe the bug or the
   change you want.
2. Fork the repository, and make a branch.
3. Keep each pull request to one change, with tests.
4. Add a line to [CHANGELOG.md](./CHANGELOG.md) if users of Everyrust will notice it.
5. [Run the checks](#run-the-checks), and open the pull request against `main`.

You don't need every platform. If you can't build for one of them, say so in the pull
request, so that someone else can do that part.

## Run the checks

Always:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- --no-deps -Dclippy::pedantic -Dclippy::nursery -Dwarnings
cargo test --workspace --all-features
```

After a change to the UI layer, also test the renderers. CI doesn't run these yet.

```sh
# SwiftUI. Needs Xcode.
swift test --package-path swift/EveryrustUI

# Jetpack Compose. Needs JDK 21 and the Android SDK.
(cd examples/notes-native/android && ./gradlew :everyrust-ui:testDebugUnitTest)

# HTML. Open http://127.0.0.1:8080/test.html. The title says "All passed".
(cd examples/notes-native && cargo run -p notes_web)
```

## Add a widget

First, check that you need one. If you can build it from other widgets, it is a
[function in your app](./README.md#make-your-own). Everyrust itself is for controls that
the platforms draw in their own way.

A good widget says what something means, and not how it looks. It has no colours or
sizes in points, and each platform picks its usual style.

This example adds a `Badge`, a short status such as "New". Search for `Toggle` in the
same files to see a widget that also sends events.

### 1. Describe it in Rust

In [`everyrust_ui/src/node.rs`](./everyrust_ui/src/node.rs), add a variant to `Widget`. This
is what the renderers receive, as JSON:

```rust
Badge {
    label: String,
},
```

Then add the type that apps use:

```rust
/// A short status, such as "New" or "3 left".
#[derive(Debug, Clone)]
pub struct Badge {
    label: String,
}

impl Badge {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

impl<Event> From<Badge> for Node<Event> {
    fn from(badge: Badge) -> Self {
        Self::new(Widget::Badge { label: badge.label })
    }
}
```

Export `Badge` in [`everyrust_ui/src/lib.rs`](./everyrust_ui/src/lib.rs), in `pub use node::{…}`
and in `prelude`.

### 2. Draw it in browsers

In [`everyrust_ui/src/web/dom.rs`](./everyrust_ui/src/web/dom.rs), `make` creates the element
and `paint` fills it, now and after each change:

```rust
// In `make`:
Widget::Badge { .. } => self.create("span", "er-badge"),

// In `paint`:
Widget::Badge { label } => element.set_text_content(Some(label)),
```

Its style goes in [`style.css`](./everyrust_ui/src/web/style.css), as `.er-badge`.

### 3. Draw it with SwiftUI

In [`Protocol.swift`](./swift/EveryrustUI/Sources/EveryrustUI/Protocol.swift), add a case to
`Widget` and read it from the JSON:

```swift
case badge(label: String)

// In `init(from:)`:
case "badge": self = try .badge(label: c.decode(String.self, forKey: .label))
```

In [`NodeView.swift`](./swift/EveryrustUI/Sources/EveryrustUI/NodeView.swift), draw it:

```swift
case .badge(let label):
    Text(label)
        .font(.caption.bold())
        .padding(.horizontal, 8)
        .padding(.vertical, 2)
        .background(.tint.opacity(0.15), in: .capsule)
```

### 4. Draw it with Jetpack Compose

In [`Protocol.kt`](./android/everyrust-ui/src/main/kotlin/com/everyrust/ui/Protocol.kt), add it
to `Widget`:

```kotlin
@Serializable @SerialName("badge") data class Badge(val label: String) : Widget
```

In [`NodeView.kt`](./android/everyrust-ui/src/main/kotlin/com/everyrust/ui/NodeView.kt), draw it.
`Badge` here is the one from `androidx.compose.material3`:

```kotlin
is Widget.Badge -> Badge(modifier) { Text(widget.label) }
```

### 5. Test it

The three renderers have to read the same JSON. Add the widget to `Gallery` in
[`everyrust_ui/tests/contract.rs`](./everyrust_ui/tests/contract.rs), with a value that changes:

```rust
.child(Badge::new(if model.changed { "Sold out" } else { "New" }))
```

Write the new JSON to the fixtures, and look at the difference before you commit it:

```sh
UPDATE_FIXTURES=1 cargo test -p everyrust_ui --test contract
git diff swift/EveryrustUI/Tests/EveryrustUITests/Fixtures
```

Check for the widget in `EngineTests.swift` and `EngineTest.kt`, which read those fixtures.
Then add it to the "Widgets" tab of
[`examples/notes-native`](./examples/notes-native/shared/src/lib.rs), look at it on each
platform you can, and [run the checks](#run-the-checks).

### 6. Finish

- Add it to the list in [`everyrust_ui/README.md`](./everyrust_ui/README.md) and to the
  changelog.
- Put a screenshot for each platform in the pull request.
- Try it with a screen reader, in dark mode and with large text.

### If it sends events

- Give its type a function that makes the event, such as `on_change` in `Toggle`, and keep it
  in the node's `handler`. Use a `Handler` that exists if one fits, such as `Press`.
- For a new kind of event, add it to `Handler` in `node.rs`, to `Action` and `dispatch` in
  [`runtime.rs`](./everyrust_ui/src/runtime.rs), to `Action` in both `Protocol` files, to
  [`web/mod.rs`](./everyrust_ui/src/web/mod.rs), and to the fixture `events.json`.
- The model decides what is shown. After an event, the control shows what `view` says, even
  if the user chose something else.

## Add an icon

Add a variant to `IconName` in `node.rs`, and then the matching symbol in each renderer: an SF
Symbol in Swift, a Material icon in Kotlin, and an SVG path in `web`. Search for
`IconName` to find the places.

## License

Contributions are licensed under the [Apache License 2.0](./LICENSE).
