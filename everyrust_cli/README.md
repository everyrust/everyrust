# The `everyrust` command

Creates an app that runs on iOS, Android and the web, and reloads its code while you work:

```sh
curl -fsSL https://raw.githubusercontent.com/everyrust/everyrust/main/install.sh | sh
everyrust new my-app --id bt.example.myapp
```

The command goes into the `bin` folder of Cargo, or into `~/.local/bin` if there is none. The
comment in [`install.sh`](../install.sh) says how to choose another folder or version.
To get a newer version, run the same line again.

The app has two features, notes and settings with a language, and tests for both. Its
[README](./template/README.md) explains the folders. The files for each
platform come from [`examples/notes-native`](../examples/notes-native), and the rest from
[`template`](./template).

## Run and build

These commands are not in a release yet. Until they are, install them with
`cargo install --git https://github.com/everyrust/everyrust everyrust_cli`.

Start them anywhere in the folder of your app. `everyrust --help` has all options.

```sh
everyrust run                      # on the device that is running. If there are more, it asks
everyrust run -d ios               # or android, web, or an id or name from `everyrust devices`
everyrust run -d web --port 8081
everyrust run --profile            # or --release. Without hot reload, and with the log of the app
```

A simulator or emulator that is stopped is started. While the app is open, write `r` and Enter to
start it again, `s` for a screenshot, and `q` to stop. In a browser, use the browser for these.

A **phone** needs this once:

- Android: turn on USB debugging in the developer options, connect the cable, and allow this
  computer on the phone.
- iPhone: connect the cable, trust this computer, and turn on Developer Mode in Settings, Privacy &
  Security. Then add your team to `apple/project.yml`; `everyrust run` says how. Hot reload goes
  through the Wi-Fi, so the iPhone has to be in the same one as the Mac. We have only tried this on
  a simulator yet.

### Scan a code instead of a cable

```sh
everyrust run --wifi
```

This shows a code. Scan it with the camera of a phone in the same Wi-Fi. The page that opens has a
link to open the app, which then has hot reload. On Android, the page can also install the app. An
iPhone needs to have it already, from one `everyrust run` with a cable, because Apple allows no
other way without TestFlight.

To give an Android phone a build that doesn't need your computer:

```sh
everyrust build apk --profile --qr
```

- If the page doesn't open, the Wi-Fi may keep its devices apart, as many at work do. Use the
  hotspot of the phone for both, or a cable.
- With a VPN or more than one network, `--host 192.168.1.5` says which address the phone uses.
- The code has a secret, which is new each time. Without it, nobody in the network gets the page or
  the app. What the phone and the computer say is not encrypted, so use a network that you trust.
- The app asks before it connects, and only connects to an address in a local network.
- Only debug builds have this. An app that you made before needs `apple/debug-info.sh` and
  `postBuildScripts` in `apple/project.yml`, as in
  [`examples/notes-native`](../examples/notes-native/apple).

| Build                        | Result                                                                |
| ---------------------------- | --------------------------------------------------------------------- |
| `everyrust build web`        | The folder `target/web/site`, for any web server                      |
| `everyrust build ipa`        | An `.ipa` for the App Store and TestFlight. Needs your team           |
| `everyrust build ios`        | An `.app` for a device, or for a simulator with `--simulator`         |
| `everyrust build appbundle`  | An `.aab` for Google Play                                             |
| `everyrust build apk`        | An `.apk`. With `--profile`, any phone can install it                 |

A build is for users, unless you add `--profile` or `--debug`. For iOS without a team, use
`--no-codesign`, for example to try a build in CI. A new app has no key for Android. Until you
[add one](https://developer.android.com/studio/publish/app-signing), a release `.apk` can't be
installed, and Google Play doesn't take the `.aab`. The command says so.

The commands use `xcodegen`, `xcodebuild`, Gradle and Cargo. You can also use these, Xcode and
Android Studio yourself. What they say in a build is in the folder `target/everyrust` of the app.

If you know Flutter:

| Flutter                              | Everyrust                                                     |
| ------------------------------------ | ------------------------------------------------------------- |
| `flutter create`                     | `everyrust new`, or `create`                                  |
| `flutter run`, `attach`              | `everyrust run`, and `attach` or `dev`                        |
| `flutter build`                      | `everyrust build`                                             |
| `flutter devices`, `emulators`       | The same                                                      |
| `flutter install`, `logs`, `screenshot` | The same                                                   |
| `flutter symbolize`                  | The same, for Android. Xcode does it for iOS                  |
| `flutter test`, `analyze`, `clean`   | The same                                                      |
| `dart format`                        | `everyrust format`                                            |
| `flutter pub`                        | `everyrust pub`, or Cargo itself                              |
| `flutter doctor`, `precache`         | The same                                                      |
| `flutter upgrade`                    | `everyrust upgrade` for the command, and `everyrust update` for an app |
| `flutter downgrade`                  | `everyrust downgrade <version>`                               |
| `flutter bash-completion`            | `everyrust completion <bash, zsh or fish>`                    |
| `flutter gen-l10n`                   | Not needed. Texts are Rust code in `src/core/i18n`            |
| `flutter channel`, `config`, `custom-devices` | Not needed. There is one channel and nothing to set  |
| `flutter drive`, `widget-preview`    | None yet                                                      |
| `flutter build aar`, `ios-framework` and others for an existing app | None yet                       |
| `flutter build macos`                | None. Everyrust is for iOS, Android and the web               |

For completion in zsh, add `source <(everyrust completion zsh)` to `~/.zshrc`, after `compinit`.

## The copy of Everyrust in an app

The command has the crates and the Swift and Kotlin code of Everyrust in it, and writes them to the
folder `.everyrust` of a new app. Commit that folder: everyone who works on the app then has the
same version. Don't change it, because this replaces it with the version of the command:

```sh
everyrust update
```

[The changelog](../CHANGELOG.md) says what is different, and what an app has to change.

For work on Everyrust itself, let an app use your clone, through a relative path:

```sh
cargo run -p everyrust_cli -- new ../my-app --path .
```

## Release a version

1. In a pull request, set `version` in `everyrust_cli/Cargo.toml`, give the changes in
   `CHANGELOG.md` that version, and write `RELEASE_NOTES.md`. The workflow `release` builds the
   command for each system and tries it.
2. After the merge, push a tag such as `v0.0.1`. The same workflow then makes the release.

## Hot reload

`everyrust run` has it for iOS simulators, Android emulators, Android phones with a cable, and
browsers. After you save a Rust file, the open app has the new code.

To start the app from Xcode or Android Studio, run this first, in the folder of your app:

```sh
everyrust dev
```

The app on the phone still draws everything and does the work, such as HTTP and storage. Only its
Rust code runs on your computer, so no build for the phone is needed. New code starts with an empty
model, and then gets everything that happened so far again: each press, each typed letter, and each
answer from a server or the storage. Nothing is asked or saved a second time. So the app is where
it was, and the model needs nothing special for it.

- If the code doesn't compile, the app goes on with the old code.
- If the app panics, it goes back to where it was before.
- A press is found again by its button's key or label. If the button is gone, the press is left
  out, and so may be what came after it.
- A change in the start of the app counts too, because the app really starts again.
- The time, or anything else that your code reads without an effect, can differ the second time.
- After a change in Swift, Kotlin or the `Cargo.toml` of the iOS or Android project, build the app
  again.
- If you stop the command, the app starts again with the code that was built into it.
- An iPhone connects through the Wi-Fi, also with a cable. After it was away for long, open the app
  again.

It listens on port 7878, only on your own computer. With `--wifi`, or for an iPhone, it listens in
your network too, for apps that know the secret. It is not in a profile or release build. A
debug build on a phone trusts what answers on that port, so don't give debug builds to users.

## Add a widget

In the folder of your app:

```sh
everyrust add        # says which widgets there are
everyrust add bento  # creates src/core/ui/bento.rs
```

| Widget         | What it is                                                        |
| -------------- | ----------------------------------------------------------------- |
| `autocomplete` | A text field that suggests options from a list that you give it   |
| `bento`        | Cards of different widths that fill every row, for phone and wide |

The file is Rust code made of the widgets in `everyrust_ui`. It is yours: change it as you
like. The comment in it says what to add to your model and events. The command never replaces
a file, so an app does not get later changes to a widget.

The widgets are in [`kit`](./kit). To make a new one, add its file there and its name in
`src/kit.rs`.
