# Notes (native UI from Rust)

A notes app whose whole UI is in [`shared/src/lib.rs`](./shared/src/lib.rs). The
Swift and Kotlin code only opens a window. Notes are
saved on the device after each change. "Get an idea" adds a sentence from
`https://api.github.com/zen` to a note.

**iOS** needs Xcode, `xcodegen`, and the Rust target `aarch64-apple-ios-sim`:

```sh
cd apple && xcodegen && open NotesApp.xcodeproj
```

**Android** needs JDK 21, the Android SDK 36, NDK 28.2.13676358, and the Rust target
`aarch64-linux-android`. Only 64-bit ARM is set up. Start an emulator or connect a
phone, and then:

```sh
cd android && ./gradlew :app:installDebug
```

The "10,000 rows" tab is there to try a long list.
