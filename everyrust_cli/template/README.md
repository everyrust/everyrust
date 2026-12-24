# {{display}}

An app for iOS, Android and the web, made with Everyrust. The whole app is in
[`shared/src`](./shared/src). Change it there, and run it again.

- `lib.rs`: what the app knows, and what happens after each event
- `theme.rs`: the colour and shape of all buttons, with exceptions for a platform
- `ui`: the app's own widgets, such as `app_button`. `everyrust add` lists more that you can
  copy into it
- `screens`: one file for each screen, made of those widgets

## Run

**Web**, at `http://localhost:8080`:

```sh
cargo run -p {{crate}}_web
```

**iOS** needs Xcode and `xcodegen`. Then press Run in Xcode:

```sh
cd apple && xcodegen && open {{type}}.xcodeproj
```

**Android** needs JDK 21, the Android SDK 36 and NDK 28.2.13676358. Start an emulator or
connect a phone, and then:

```sh
cd android && ./gradlew :app:installDebug
```

## Test

```sh
cargo test
```

## Good to know

- The app's id is `{{id}}`. Choose your own before you publish the app. It is in
  `apple/project.yml`, `android/app/build.gradle.kts` and `MainActivity.kt`.
- There is no app icon or release signing yet.
- Everyrust is not published, so the app uses the copy at `{{everyrust}}`. If you move
  one of them, change the path in `Cargo.toml`, `apple/project.yml` and
  `android/settings.gradle.kts`.
