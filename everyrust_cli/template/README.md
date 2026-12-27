# {{display}}

An app for iOS, Android and the web, made with Everyrust. The whole app is in
[`src`](./src). Change it there, and run it again.

```text
src
├── lib.rs              the start of the app
├── app.rs              puts the features together
├── core                what all features share
│   ├── api             ApiClient, and why a request failed
│   ├── cache.rs        keeps answers of the API for some minutes
│   ├── constants       fixed values, such as the names of saved values
│   ├── enums           choices, such as Language
│   ├── env             the URL of the API and the level of the log, for each build
│   ├── i18n            the texts, with a file for each language
│   ├── logger.rs       shows `log::info!` and others on each platform
│   ├── security        keeps secrets, such as the token of the user
│   ├── storage.rs      keeps values on the device
│   ├── theme           colours, and the shape of buttons
│   ├── ui              the app's own widgets. `everyrust add` copies more into it
│   └── utils           empty. For small functions
└── features            one folder for each feature
    ├── notes
    │   ├── domain.rs   its rules, in plain Rust
    │   ├── data.rs     loads and saves
    │   ├── state.rs    what it knows, what can happen, and what then changes
    │   └── screen.rs   what the user sees
    └── settings
```

A feature uses `core`, but never another feature, and `core` knows no feature. The folders
`apple`, `android` and `web` only start the app on each platform. Images that are part of
the app go in `assets/images`.

## Make it yours

`notes` is only an example, so that you see how a feature is made. To remove it:

1. Delete the folder `src/features/notes` and the file `tests/notes.rs`.
2. Delete its lines in `src/features/mod.rs`, `src/app.rs`, `src/core/i18n` and
   `src/core/constants/storage_keys.rs`. The compiler finds those that you forget.

Git doesn't keep empty folders, so some have a file `.gitkeep`. Delete it when there is
something else in the folder.

## App icon

The app has the icon of Everyrust until you replace these files with your own:

| Platform | File                                                                                    |
| -------- | --------------------------------------------------------------------------------------- |
| iOS      | `apple/App/Assets.xcassets/AppIcon.appiconset/AppIcon.png`, 1024 × 1024, not transparent |
| Android  | `ic_launcher_foreground.xml` and `ic_launcher_monochrome.xml` in `android/app/src/main/res/drawable`. In Android Studio, choose New, Image Asset |
| Web      | `web/page/icon.svg` and `web/page/apple-touch-icon.png`, 180 × 180                      |

## Run

```sh
everyrust run               # on the device that is running. If there are more, it asks
everyrust run -d ios        # or android, web, or a name from `everyrust devices`
everyrust run --wifi        # shows a code to scan with a phone
everyrust run --port 8081   # in the browser, if another app uses port 8080
```

After you change the code and save, the open app has the new code. `everyrust doctor` says what is
missing on your computer. The web needs only Rust. iOS needs Xcode and `xcodegen`. Android needs
JDK 21, the Android SDK 36 and NDK 28.2.13676358.

You can also use the tools of each platform. `everyrust dev` then has the hot reload for iOS and
Android:

| Platform | Command                                                                       |
| -------- | ----------------------------------------------------------------------------- |
| Web      | `cargo run -p {{crate}}_web`                                                  |
| iOS      | `cd apple && xcodegen && open {{type}}.xcodeproj`, and then Run               |
| Android  | `cd android && ./gradlew :app:installDebug`, and then open the app            |

## Debug, profile and production

Each build has the values of one file in the folder [`env`](./env):

| File              | Run                       | Build                             | Xcode            | Gradle                 |
| ----------------- | ------------------------- | --------------------------------- | ---------------- | ---------------------- |
| `debug.json`      | `everyrust run`           | `everyrust build apk --debug`     | Run              | `:app:installDebug`    |
| `profile.json`    | `everyrust run --profile` | `everyrust build apk --profile`   | Product, Profile | `:app:installProfile`  |
| `production.json` | `everyrust run --release` | `everyrust build apk`             | Product, Archive | `:app:assembleRelease` |

Instead of `apk`, build `appbundle` for Google Play, `ipa` for the App Store, or `web`.

For a new value, add it to `Env` in `src/core/env/mod.rs` and to all three files. They are part
of the app, and everyone can read them, so don't put secrets there.

## Update Everyrust

The folder `.everyrust` is a part of the app, so commit it. Don't change it, because this command
replaces it with the version that the command has:

```sh
everyrust update
```

## Test

The tests are in [`tests`](./tests), with a file for each feature. They use the app from the
outside: they send events, and look at the state and at the work that a feature asks for.

```sh
everyrust test                  # all
everyrust test --test notes     # one file
```

## Good to know

- The app's id is `{{id}}`. Choose your own before you publish the app. It is in
  `apple/project.yml`, `android/app/build.gradle.kts` and `MainActivity.kt`.
- There is no release signing yet. `everyrust build` says what is missing.
- What `core/storage.rs` and `core/cache.rs` save is not encrypted. Passwords and tokens belong
  in `core/security`, which uses the Keychain of iOS and the Keystore of Android. A browser has
  no such place, so there it gives an error.
- Everyrust is in `{{everyrust}}`. Everyone who works on the app has the same version, also
  without the command `everyrust`.
