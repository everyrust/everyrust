# Everyrust

## Native first

What the user sees is always the platform's own: SwiftUI on Apple, Jetpack Compose with
Material 3 on Android, and HTML elements in a browser. Rust only says what things mean.

For each widget, on each platform, take the first of these that exists:

1. **The platform's control for it**, such as `DisclosureGroup`, `SearchBar` or `<details>`.
2. **The platform's documented pattern**, made of its own parts. Material has no accordion,
   so ours is a `Card` with `ListItem`s and `AnimatedVisibility`.
3. **Nothing.** Don't draw a control ourselves, and don't copy the look of one platform on
   another. Talk about it first.

This also means:

- **On Android, always use Material 3.** Take the Material 3 composable, also when Google has an
  older control for the same thing, such as `PlayerView` for a video. If a Material 3 library
  leaves something out, add it from other Material 3 parts.
- Colours, fonts, spacing, motion and touch feedback are the platform's defaults. The only
  exceptions are what the app sets in its `Theme`.
- A screen reader gets the state from the control, such as "expanded", and not from words
  that we put in a label.
- If a platform has its own control for something, it is a widget in `everyrust_ui`. The
  kit of `everyrust add` is only for arrangements of such widgets, such as a bento grid.
- The platforms may look and behave differently. That is the purpose.
- Before a widget is done, look at it on iOS, Android and the web, next to what the
  platform's own apps do.
