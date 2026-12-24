# The `everyrust` command

Creates an app that runs on iOS, Android and the web:

```sh
cargo install --path everyrust_cli
everyrust new my-app --id bt.example.myapp
```

You can also run it without installing it: `cargo run -p everyrust_cli -- new ../my-app`.

The app is a small counter that saves its number, with one test. The files for each
platform come from [`examples/notes-native`](../examples/notes-native), and the rest from
[`template`](./template).

An app uses the copy of Everyrust that this command was built from, through a relative path.

## Add a widget

In the folder of your app:

```sh
everyrust add            # says which widgets there are
everyrust add accordion  # creates shared/src/ui/accordion.rs
```

| Widget         | What it is                                                        |
| -------------- | ----------------------------------------------------------------- |
| `accordion`    | Sections with a title that open and close, one at a time          |
| `autocomplete` | A text field that suggests options from a list that you give it   |
| `bento`        | Cards of different widths that fill every row, for phone and wide |

The file is Rust code made of the widgets in `everyrust_ui`. It is yours: change it as you
like. The comment in it says what to add to your model and events. The command never replaces
a file, so an app does not get later changes to a widget.

The widgets are in [`kit`](./kit). To make a new one, add its file there and its name in
`src/kit.rs`.
