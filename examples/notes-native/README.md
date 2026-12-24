# Notes (native UI from Rust)

A notes app whose whole UI is in [`shared/src/lib.rs`](./shared/src/lib.rs). The
Swift, Kotlin and HTML files only open a window. Notes are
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

**Browsers** need only the Rust target `wasm32-unknown-unknown`:

```sh
cargo run -p notes_web
```

Then open `http://localhost:8080`. `cargo run -p notes_web -- build` writes the files for
a web server to `target/web/site`; leave out `test.html`, which has the browser tests.

In a wide window, such as on a tablet, the list and the open note are next to each other.

The "10,000 rows" tab is there to try a long list, and the "Widgets" tab to try images, a video, a
switch, a sheet and alerts. The "Pictures" tab has much to draw: 200 rows with photos, which
it loads from `https://picsum.photos` when you open it. "Shuffle" moves them all.
