# Notes (native UI from Rust)

A notes app whose whole UI is in [`shared/src/lib.rs`](./shared/src/lib.rs). The
Swift code only opens a window. Notes are kept in memory, and are lost when the
app closes.

You need Xcode, `xcodegen`, and the Rust target `aarch64-apple-ios-sim`.

```sh
cargo test
cd apple && xcodegen && open NotesApp.xcodeproj
```

The "10,000 rows" tab is there to try a long list.
