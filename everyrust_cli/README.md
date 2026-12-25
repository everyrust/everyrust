# The `everyrust` command

Creates an app that runs on iOS, Android and the web, and reloads its code while you work:

```sh
curl -fsSL https://raw.githubusercontent.com/everyrust/everyrust/main/install.sh | sh
everyrust new my-app --id bt.example.myapp
```

The command goes into the `bin` folder of Cargo, or into `~/.local/bin` if there is none. The
comment in [`install.sh`](../install.sh) says how to choose another folder or version. To get a
newer version, run the same line again.

The app has two features, notes and settings with a language, and tests for both. Its
[README](./template/README.md) explains the folders. The files for each
platform come from [`examples/notes-native`](../examples/notes-native), and the rest from
[`template`](./template).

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

In the folder of your app:

```sh
everyrust dev
```

Then start the debug version of the app in an iOS simulator, an Android emulator, or an Android
phone with a cable. After you save a Rust file, the open app has the new code. For the web, do
nothing: `cargo run -p my_app_web` does the same for the open page.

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
- An iPhone with a cable can't connect yet. Use a simulator.

It listens on port 7878, only on your own computer. It is not in a profile or release build. A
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
