# Everyrust 0.0.1

The first release. You write an app once, in Rust, and it runs on iOS, Android and the web with the native controls of each platform: SwiftUI, Jetpack Compose with Material 3, and HTML.

It is an early version, to try and to build with us. Names and functions can still change between releases.

## Start

You need [Rust](https://rustup.rs) on macOS or Linux. iOS also needs Xcode and `xcodegen`, and Android needs JDK 21, the Android SDK and the NDK.

```sh
curl -fsSL https://raw.githubusercontent.com/everyrust/everyrust/main/install.sh | sh
everyrust new my-app
cd my-app
cargo run -p my_app_web
```

Then open `http://localhost:8080`.

## What is in it

- **Native UI from Rust:** lists, forms, tabs, sheets, alerts, search, date pickers, images, video and more, with one theme for the app.
- **Hot reload** on iOS, Android and the web. The app stays on the screen where it was.
- **Apps that work offline:** a SQLite database on the device, and jobs that are sent when there is a connection again.
- **Secrets** in the Keychain of iOS and the Keystore of Android.
- **Photos, camera, share, copy and paste, haptics and device information** as plugins. You can write your own in Swift and Kotlin.
- **An app with a structure:** `everyrust new` makes one with features, settings, two languages and tests.

## What to know before you start

- In a browser, the database and the storage for secrets are not available yet.
- A new app has no release signing. Set it up before you publish the app.
- Hot reload doesn't reach an iPhone with a cable yet. Use a simulator.
- There is no download for Windows.

[The changelog](https://github.com/everyrust/everyrust/blob/main/CHANGELOG.md) has every change, and [the roadmap](https://github.com/everyrust/everyrust/blob/main/docs/roadmap.md) says what comes next. Tell us what you need in [the discussion](https://github.com/everyrust/everyrust/discussions/23).

Everyrust started as a fork of [Crux](https://github.com/redbadger/crux) by Red Badger.
